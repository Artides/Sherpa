import { describe, expect, it } from "vitest";
import * as api from "../src/core/api.js";
import { contractCases, checkObservation, invariantVectors } from "../src/core/interpreter/samples.js";
import { ClaudeCodeProvider, transcript } from "../src/core/model/claude-code.js";
import { providerResolver, registerProvider } from "../src/core/model/providers.js";
import { ScriptedProvider } from "../src/core/model/scripted.js";
import { ProviderUnavailable, type ProviderCall } from "../src/core/model/types.js";
import { Workspace } from "../src/core/workspace.js";
import { NOW, sampleCopy } from "./support/stand-in.js";

const call = (extra: Partial<ProviderCall> = {}): ProviderCall => ({ model: "claude-haiku-5-5", label: "t", system: [{ text: "You add." }], messages: [{ role: "user", content: "1 + 1" }], maxTokens: 100, ...extra }) as ProviderCall;
const answer = (data: object) => JSON.stringify({ is_error: false, stop_reason: "end_turn", usage: { input_tokens: 10, output_tokens: 2 }, ...data });

describe("the provider that uses the login of the Claude Code command", () => {
  it("runs the command headless with no tools, no settings and no session, and asks for the schema", async () => {
    let seen: { args: string[]; stdin: string } | undefined;
    const provider = new ClaudeCodeProvider({ run: async (args, stdin) => ((seen = { args, stdin }), answer({ structured_output: { sum: 2 } })) });
    const result = await provider.call(call({ output: { schema: { type: "object" } }, effort: "low" }));
    expect(result).toMatchObject({ blocks: [{ type: "text", text: '{"sum":2}' }], stop: "end", usage: { input: 10, output: 2 } });
    const args = seen!.args;
    expect(args.slice(0, 3)).toEqual(["-p", "--model", "claude-haiku-5-5"]);
    expect(args[args.indexOf("--tools") + 1]).toBe("");
    for (const flag of ["--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence"]) expect(args).toContain(flag);
    expect(args[args.indexOf("--json-schema") + 1]).toBe('{"type":"object"}');
    expect(args[args.indexOf("--effort") + 1]).toBe("low");
    expect(seen!.stdin).toContain("1 + 1");
    // The command reports no model of its own: the answering model is read from the keys of modelUsage.
    expect(result.model).toBeUndefined();
    const reported = new ClaudeCodeProvider({ run: async () => answer({ structured_output: { sum: 2 }, modelUsage: { "claude-haiku-5-5": {}, "claude-other": {} } }) });
    expect((await reported.call(call())).model).toBe("claude-haiku-5-5");
    const other = new ClaudeCodeProvider({ run: async () => answer({ structured_output: { sum: 2 }, modelUsage: { "claude-sonnet-5-5": {} } }) });
    expect((await other.call(call())).model).toBe("claude-sonnet-5-5");
  });

  it("gives the engine's tools to a model that has none: one tool call per answer, as structured output", async () => {
    const provider = new ClaudeCodeProvider({ run: async () => answer({ structured_output: { action: "tool", tool: "check", input: "{}", text: "" } }) });
    const tools = [{ name: "check", description: "Checks.", inputSchema: { type: "object" } }];
    expect(await provider.call(call({ tools }))).toMatchObject({ blocks: [{ type: "tool_use", name: "check", input: {} }], stop: "tool_use" });
    const done = new ClaudeCodeProvider({ run: async () => answer({ structured_output: { action: "final", tool: "", input: "", text: "done" } }) });
    expect(await done.call(call({ tools }))).toMatchObject({ blocks: [{ type: "text", text: "done" }], stop: "end" });
    const text = transcript([{ role: "user", content: "go" }, { role: "assistant", content: [{ type: "tool_use", id: "tu_1", name: "check", input: {} }] }, { role: "user", content: [{ type: "tool_result", toolUseId: "tu_1", content: "The build fails." }] }]);
    expect(text).toContain("The build fails.");
    expect(text).toContain("check");
  });

  it("tells a limit or an overload from a failure, and passes on a refusal", async () => {
    const limited = new ClaudeCodeProvider({ run: async () => JSON.stringify({ is_error: true, api_error_status: 429, result: "rate limit" }) });
    await expect(limited.call(call())).rejects.toBeInstanceOf(ProviderUnavailable);
    const usage = new ClaudeCodeProvider({ run: async () => JSON.stringify({ is_error: true, result: "Claude usage limit reached" }) });
    await expect(usage.call(call())).rejects.toBeInstanceOf(ProviderUnavailable);
    const broken = new ClaudeCodeProvider({ run: async () => JSON.stringify({ is_error: true, api_error_status: 400, result: "invalid model" }) });
    await expect(broken.call(call())).rejects.toThrow(/the command failed: invalid model/);
    const refused = new ClaudeCodeProvider({ run: async () => answer({ stop_reason: "refusal" }) });
    expect((await refused.call(call())).stop).toBe("refusal");
    await expect(new ClaudeCodeProvider({ run: async () => "not json" }).call(call())).rejects.toThrow(/gave no JSON/);
  });
});

describe("the provider registry", () => {
  it("takes an adapter under a name, gives it its settings, and lets one role use another provider than the rest", async () => {
    const local = new ScriptedProvider([{ label: "interview.turn*", output: { done: true, question: "" }, repeat: true }]);
    let settings: unknown;
    registerProvider("local-test", (s) => ((settings = s), local));
    const resolve = providerResolver({ providers: { "local-test": { baseUrl: "http://localhost:11434" } } });
    expect(await resolve("local-test")).toBe(local);
    expect(settings).toEqual({ baseUrl: "http://localhost:11434" });
    expect(() => providerResolver({})("nowhere")).toThrow(/no adapter is registered under that name \(known: anthropic, claude-code, openai-compatible, local-test\)/);
  });

  it("the configuration accepts any provider name and settings, and a provider per role", () => {
    const root = sampleCopy();
    const ws = Workspace.load(root);
    expect(ws.config!["provider"]).toBe("claude-code");
    expect(api.irCheck(root).diagnostics.filter((d) => d.file.endsWith("config.yaml"))).toEqual([]);
    void NOW;
  });
});

describe("what the core computes for a pack's tests", () => {
  it("tries each invariant on both sides of the numbers it mentions", () => {
    const ws = Workspace.load(sampleCopy());
    const { invariants } = invariantVectors(ws, ws.file("notes.domain")!);
    const titles = invariants.filter((v) => v.type === "Note").map((v) => [[...((v.value as any).title as string)].length, v.broken]);
    expect(titles).toContainEqual([120, null]);
    expect(titles).toContainEqual([121, "titleLength"]);
    expect(invariants.some((v) => v.broken === "titleNotBlank")).toBe(true);
  });

  it("makes contract calls that satisfy the preconditions, and judges what an implementation did by the postconditions", () => {
    const ws = Workspace.load(sampleCopy());
    const port = ws.file("notes.note-store")!;
    const cases = contractCases(ws, port);
    expect(cases.at(-1)).toMatchObject({ id: "in-order", calls: [{ operation: "list" }, { operation: "save" }] });
    expect(cases.every((c) => c.calls.every((k) => k.operation !== "save" || (k.args["note"] as any).status !== "draft"))).toBe(true);
    const save = cases.find((c) => c.calls[0]!.operation === "save")!.calls[0]!;
    expect(checkObservation(ws, port, { operation: "save", args: save.args, result: { ...(save.args["note"] as object), id: (save.args["note"] as any).id || "n1" } })).toBeUndefined();
    expect(checkObservation(ws, port, { operation: "save", args: save.args, result: { ...(save.args["note"] as object), id: "" } })).toMatch(/breaks the postcondition hasId/);
    expect(checkObservation(ws, port, { operation: "save", args: save.args, result: { id: "n1" } })).toMatch(/is not a domain\.Note/);
    expect(checkObservation(ws, port, { operation: "save", args: save.args, error: "Unavailable" })).toBeUndefined();
    expect(checkObservation(ws, port, { operation: "save", args: save.args, error: "Exploded" })).toMatch(/does not declare/);
  });
});
