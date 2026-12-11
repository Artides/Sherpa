import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { afterEach, describe, expect, it } from "vitest";
import { OpenAICompatibleProvider } from "../src/core/model/openai-compatible.js";
import { providerResolver } from "../src/core/model/providers.js";
import { ProviderUnavailable, type ProviderCall } from "../src/core/model/types.js";

/** A server that speaks the chat-completions protocol: it records what it is sent and answers what the test says. */
async function server(answer: (body: any, n: number) => { status?: number; headers?: Record<string, string>; body: unknown }) {
  const seen: { path: string; auth: string | undefined; body: any }[] = [];
  const http: Server = createServer((req, res) => {
    let raw = "";
    req.on("data", (c) => (raw += c));
    req.on("end", () => {
      const body = JSON.parse(raw);
      seen.push({ path: req.url!, auth: req.headers.authorization, body });
      const a = answer(body, seen.length);
      res.writeHead(a.status ?? 200, { "content-type": "application/json", ...a.headers });
      res.end(typeof a.body === "string" ? a.body : JSON.stringify(a.body));
    });
  });
  await new Promise<void>((done) => http.listen(0, "127.0.0.1", done));
  open.push(http);
  return { seen, baseUrl: `http://127.0.0.1:${(http.address() as AddressInfo).port}/v1` };
}
const open: Server[] = [];
afterEach(() => {
  for (const s of open.splice(0)) s.close();
  delete process.env["SHERPA_TEST_KEY"];
});

const said = (content: string, extra: object = {}) => ({ body: { choices: [{ message: { role: "assistant", content }, finish_reason: "stop", ...extra }], usage: { prompt_tokens: 120, completion_tokens: 7, prompt_tokens_details: { cached_tokens: 100 } } } });
const call = (over: Partial<ProviderCall> = {}): ProviderCall => ({ label: "t", model: "local-model", maxTokens: 500, system: [{ text: "You check." }, { text: "The file." }], messages: [{ role: "user", content: "Is it so?" }], ...over });
const SCHEMA = { type: "object", required: ["holds"], properties: { holds: { type: "boolean" } }, additionalProperties: false };

describe("the adapter for servers that speak the chat-completions protocol", () => {
  it("sends the system prompt, the messages and the schema, and reads the answer and what it cost", async () => {
    const s = await server(() => said('{"holds":true}'));
    process.env["SHERPA_TEST_KEY"] = "k-123";
    const provider = new OpenAICompatibleProvider({ baseUrl: `${s.baseUrl}/`, apiKeyEnv: "SHERPA_TEST_KEY" });
    const result = await provider.call(call({ output: { schema: SCHEMA } }));
    expect(s.seen[0]).toMatchObject({ path: "/v1/chat/completions", auth: "Bearer k-123" });
    expect(s.seen[0]!.body).toMatchObject({
      model: "local-model",
      max_tokens: 500,
      messages: [{ role: "system", content: "You check.\n\nThe file." }, { role: "user", content: "Is it so?" }],
      response_format: { type: "json_schema", json_schema: { name: "answer", strict: true, schema: SCHEMA } },
    });
    expect(result).toMatchObject({ blocks: [{ type: "text", text: '{"holds":true}' }], stop: "end", usage: { input: 20, output: 7, cacheRead: 100, cacheWrite: 0 } });
  });

  it("carries a tool loop: the tools offered, the call the model makes, and the result that goes back", async () => {
    const s = await server((_b, n) =>
      n === 1 ? { body: { choices: [{ message: { role: "assistant", content: null, tool_calls: [{ id: "c1", type: "function", function: { name: "read_file", arguments: '{"path":"a.swift"}' } }] }, finish_reason: "tool_calls" }], usage: {} } } : said("done"),
    );
    const provider = new OpenAICompatibleProvider({ baseUrl: s.baseUrl });
    const tools = [{ name: "read_file", description: "Reads a file.", inputSchema: { type: "object", properties: { path: { type: "string" } } } }];
    const first = await provider.call(call({ tools }));
    expect(first).toMatchObject({ stop: "tool_use", blocks: [{ type: "tool_use", id: "c1", name: "read_file", input: { path: "a.swift" } }] });
    expect(s.seen[0]!.auth).toBeUndefined();
    expect(s.seen[0]!.body.tools).toEqual([{ type: "function", function: { name: "read_file", description: "Reads a file.", parameters: tools[0]!.inputSchema } }]);
    await provider.call(call({ tools, messages: [{ role: "user", content: "Go." }, { role: "assistant", content: first.blocks }, { role: "user", content: [{ type: "tool_result", toolUseId: "c1", content: "let a = 1" }] }] }));
    expect(s.seen[1]!.body.messages.slice(1)).toEqual([
      { role: "user", content: "Go." },
      { role: "assistant", content: null, tool_calls: [{ id: "c1", type: "function", function: { name: "read_file", arguments: '{"path":"a.swift"}' } }] },
      { role: "tool", tool_call_id: "c1", content: "let a = 1" },
    ]);
  });

  it("asks a server that only promises JSON for an object and gives it the schema in words; a server that cannot is said to have no structured output", async () => {
    const s = await server(() => said('{"holds":false}'));
    await new OpenAICompatibleProvider({ baseUrl: s.baseUrl, structuredOutput: "json_object" }).call(call({ output: { schema: SCHEMA } }));
    expect(s.seen[0]!.body.response_format).toEqual({ type: "json_object" });
    expect(s.seen[0]!.body.messages.at(-1)).toMatchObject({ role: "system", content: expect.stringContaining('"required":["holds"]') });
    expect(new OpenAICompatibleProvider({ baseUrl: s.baseUrl, structuredOutput: "none" }).capabilities.structuredOutput).toBe(false);
  });

  it("a busy or absent server is unavailable, so the engine waits and tries again; a refused request and a cut answer are said as they are", async () => {
    const busy = await server(() => ({ status: 429, headers: { "retry-after": "2" }, body: { error: "slow down" } }));
    const error = await new OpenAICompatibleProvider({ baseUrl: busy.baseUrl }).call(call()).catch((e) => e);
    expect(error).toBeInstanceOf(ProviderUnavailable);
    expect(error.retryAfterMs).toBe(2000);
    await expect(new OpenAICompatibleProvider({ baseUrl: "http://127.0.0.1:1/v1" }).call(call())).rejects.toBeInstanceOf(ProviderUnavailable);
    const wrong = await server(() => ({ status: 400, body: { error: "no such model" } }));
    await expect(new OpenAICompatibleProvider({ baseUrl: wrong.baseUrl }).call(call())).rejects.toThrow(/refused the request \(400\).*no such model/);
    const cut = await server(() => ({ body: { choices: [{ message: { content: '{"hol' }, finish_reason: "length" }] } }));
    expect((await new OpenAICompatibleProvider({ baseUrl: cut.baseUrl }).call(call())).stop).toBe("max_tokens");
    const refusal = await server(() => ({ body: { choices: [{ message: { content: null, refusal: "I can't." }, finish_reason: "stop" }] } }));
    expect((await new OpenAICompatibleProvider({ baseUrl: refusal.baseUrl }).call(call())).stop).toBe("refusal");
  });

  it("needs a URL, and a key only when the settings name where it is", async () => {
    expect(() => new OpenAICompatibleProvider({})).toThrow(/needs providers.openai-compatible.baseUrl/);
    const s = await server(() => said("ok"));
    await expect(new OpenAICompatibleProvider({ baseUrl: s.baseUrl, apiKeyEnv: "SHERPA_TEST_KEY" }).call(call())).rejects.toThrow(/reads its key from SHERPA_TEST_KEY, which is not set/);
    expect(s.seen).toEqual([]);
  });

  it("the configuration names a server by any name and says which adapter it speaks", async () => {
    const s = await server(() => said("ok"));
    const resolve = providerResolver({ providers: { ollama: { adapter: "openai-compatible", baseUrl: s.baseUrl } } });
    const provider = await resolve("ollama");
    expect(provider.id).toBe("ollama");
    expect((await provider.call(call())).blocks).toEqual([{ type: "text", text: "ok" }]);
    expect(() => providerResolver({ providers: { x: { adapter: "nothing" } } })("x")).toThrow(/names the provider x with the adapter nothing and no adapter is registered/);
  });
});
