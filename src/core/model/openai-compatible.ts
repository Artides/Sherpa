import type { Obj } from "../util.js";
import { ProviderUnavailable, type Block, type Capabilities, type Message, type Provider, type ProviderCall, type ProviderResult, type StopReason } from "./types.js";

type Fetch = (url: string, init: { method: string; headers: Record<string, string>; body: string; signal?: AbortSignal }) => Promise<{ ok: boolean; status: number; headers: { get(name: string): string | null }; text(): Promise<string> }>;

const STOPS: Record<string, StopReason> = { stop: "end", tool_calls: "tool_use", function_call: "tool_use", length: "max_tokens", content_filter: "refusal" };

/** The messages of a call in the chat-completions form: one tool result per message, tool calls on the assistant message. */
function messagesOf(call: ProviderCall): Obj[] {
  const out: Obj[] = [];
  const system = call.system.map((p) => p.text).join("\n\n");
  if (system) out.push({ role: "system", content: system });
  for (const message of call.messages as Message[]) {
    if (typeof message.content === "string") {
      out.push({ role: message.role, content: message.content });
      continue;
    }
    const text = message.content.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("");
    if (message.role === "assistant") {
      const calls = message.content.flatMap((b) => (b.type === "tool_use" ? [{ id: b.id, type: "function", function: { name: b.name, arguments: JSON.stringify(b.input ?? {}) } }] : []));
      out.push({ role: "assistant", content: text || null, ...(calls.length > 0 ? { tool_calls: calls } : {}) });
      continue;
    }
    for (const block of message.content) if (block.type === "tool_result") out.push({ role: "tool", tool_call_id: block.toolUseId, content: block.isError ? `error: ${block.content}` : block.content });
    if (text) out.push({ role: "user", content: text });
  }
  return out;
}

/**
 * An adapter for every server that speaks the chat-completions protocol of OpenAI: Ollama, LM Studio, llama.cpp,
 * vLLM and hosted services. Local or in the cloud is a matter of its settings under `providers.<name>`:
 *
 *   baseUrl           the URL that ends before /chat/completions, such as http://localhost:11434/v1
 *   apiKeyEnv         the environment variable that holds the key, when the server wants one; the key is never in a file
 *   structuredOutput  json_schema (default), json_object for servers that only promise JSON, or none
 *   timeoutMs         how long one call may take (default 600000)
 *
 * The engine validates every structured answer against its schema itself, whatever the server promises.
 */
export class OpenAICompatibleProvider implements Provider {
  readonly id: string;
  readonly capabilities: Capabilities;
  private readonly baseUrl: string;
  private readonly mode: "json_schema" | "json_object" | "none";
  private readonly keyEnv?: string;
  private readonly timeoutMs: number;

  constructor(
    settings: Obj,
    private readonly fetcher: Fetch = fetch as unknown as Fetch,
    id = "openai-compatible",
  ) {
    this.id = id;
    if (typeof settings["baseUrl"] !== "string" || settings["baseUrl"] === "") throw new Error(`the provider ${id} needs providers.${id}.baseUrl, such as http://localhost:11434/v1`);
    this.baseUrl = (settings["baseUrl"] as string).replace(/\/+$/, "");
    this.mode = (settings["structuredOutput"] as "json_schema" | "json_object" | "none" | undefined) ?? "json_schema";
    if (typeof settings["apiKeyEnv"] === "string") this.keyEnv = settings["apiKeyEnv"];
    this.timeoutMs = (settings["timeoutMs"] as number | undefined) ?? 600_000;
    this.capabilities = { structuredOutput: this.mode !== "none", tools: true, promptCaching: false };
  }

  async call(call: ProviderCall): Promise<ProviderResult> {
    const key = this.keyEnv ? process.env[this.keyEnv] : undefined;
    if (this.keyEnv && !key) throw new Error(`the provider ${this.id} reads its key from ${this.keyEnv}, which is not set`);
    const messages = messagesOf(call);
    // A server that only promises JSON is told the schema in words; the engine checks the answer either way.
    if (call.output && this.mode === "json_object") messages.push({ role: "system", content: `Answer with one JSON object that follows this JSON Schema, and nothing else:\n${JSON.stringify(call.output.schema)}` });
    const body = {
      model: call.model,
      max_tokens: call.maxTokens,
      messages,
      ...(call.tools ? { tools: call.tools.map((t) => ({ type: "function", function: { name: t.name, description: t.description, parameters: t.inputSchema } })) } : {}),
      ...(call.output && this.mode === "json_schema" ? { response_format: { type: "json_schema", json_schema: { name: "answer", strict: true, schema: call.output.schema } } } : {}),
      ...(call.output && this.mode === "json_object" ? { response_format: { type: "json_object" } } : {}),
    };
    let response: Awaited<ReturnType<Fetch>>;
    try {
      response = await this.fetcher(`${this.baseUrl}/chat/completions`, {
        method: "POST",
        headers: { "content-type": "application/json", ...(key ? { authorization: `Bearer ${key}` } : {}) },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(call.timeoutMs ?? this.timeoutMs),
      });
    } catch (error) {
      // The server is not there, or did not answer in time: the engine waits and tries again, then pauses.
      throw new ProviderUnavailable(`${this.id} at ${this.baseUrl} did not answer: ${error instanceof Error ? error.message : String(error)}`);
    }
    const text = await response.text();
    if (!response.ok) {
      if (response.status === 429 || response.status >= 500) {
        const after = Number(response.headers.get("retry-after"));
        throw new ProviderUnavailable(`${this.id} answered ${response.status}: ${text.slice(0, 300)}`, Number.isFinite(after) && after > 0 ? after * 1000 : undefined);
      }
      throw new Error(`${this.id} refused the request (${response.status}): ${text.slice(0, 600)}`);
    }
    let data: Obj;
    try {
      data = JSON.parse(text) as Obj;
    } catch {
      throw new Error(`${this.id} answered something that is not JSON: ${text.slice(0, 300)}`);
    }
    const choice = (data["choices"] as Obj[] | undefined)?.[0];
    if (!choice) throw new Error(`${this.id} answered without a choice: ${text.slice(0, 300)}`);
    const message = (choice["message"] ?? {}) as Obj;
    const blocks: Block[] = [];
    if (typeof message["content"] === "string" && message["content"] !== "") blocks.push({ type: "text", text: message["content"] });
    for (const [i, tool] of ((message["tool_calls"] as Obj[] | undefined) ?? []).entries()) {
      let input: unknown;
      try {
        input = JSON.parse((tool["function"]?.["arguments"] as string | undefined) || "{}");
      } catch {
        throw new Error(`${this.id} asked for the tool ${tool["function"]?.["name"]} with arguments that are not JSON`);
      }
      blocks.push({ type: "tool_use", id: (tool["id"] as string | undefined) ?? `call-${i}`, name: tool["function"]?.["name"], input });
    }
    const usage = (data["usage"] ?? {}) as Obj;
    const cached = (usage["prompt_tokens_details"]?.["cached_tokens"] as number | undefined) ?? 0;
    const refused = typeof message["refusal"] === "string" && message["refusal"] !== "";
    return {
      ...(typeof data["model"] === "string" ? { model: data["model"] as string } : {}),
      blocks,
      raw: message,
      stop: refused ? "refusal" : blocks.some((b) => b.type === "tool_use") ? "tool_use" : (STOPS[choice["finish_reason"] as string] ?? "end"),
      usage: { input: ((usage["prompt_tokens"] as number | undefined) ?? 0) - cached, output: (usage["completion_tokens"] as number | undefined) ?? 0, cacheRead: cached, cacheWrite: 0 },
    };
  }
}
