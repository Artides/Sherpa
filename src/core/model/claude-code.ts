import { spawn } from "node:child_process";
import { tempFolder } from "../random.js";
import { rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ProviderUnavailable, type Block, type Capabilities, type Message, type Provider, type ProviderCall, type ProviderResult, type ToolSpec } from "./types.js";

export interface ClaudeCodeOptions {
  /** The program to run; `claude` on the PATH by default. */
  command?: string;
  timeoutMs?: number;
  /** Replaces the process, for tests. */
  run?: (args: string[], stdin: string) => Promise<string>;
}

const TOOL_RULES = [
  "You work through tools that the engine runs for you. Each answer is one JSON object.",
  'To call a tool: {"action": "tool", "tool": "<name>", "input": "<the tool\'s input as a JSON object, serialised in a string>", "text": ""}.',
  'To end: {"action": "final", "tool": "", "input": "", "text": "<your final answer>"}.',
  "One tool per answer. The result of the tool comes back in the next message.",
].join("\n");

function toolSchema(tools: readonly ToolSpec[]): object {
  return {
    type: "object",
    additionalProperties: false,
    required: ["action", "tool", "input", "text"],
    properties: { action: { enum: ["tool", "final"] }, tool: { enum: ["", ...tools.map((t) => t.name)] }, input: { type: "string" }, text: { type: "string" } },
  };
}

function describe(tools: readonly ToolSpec[]): string {
  return tools.map((t) => `### ${t.name}\n${t.description}\nInput schema: ${JSON.stringify(t.inputSchema)}`).join("\n\n");
}

/** One prompt out of a conversation: the command answers one message at a time and keeps no session. */
export function transcript(messages: readonly Message[]): string {
  const first = messages[0];
  if (messages.length === 1 && first && typeof first.content === "string") return first.content;
  const lines: string[] = [];
  for (const message of messages) {
    const blocks: Block[] = typeof message.content === "string" ? [{ type: "text", text: message.content }] : message.content;
    for (const block of blocks) {
      if (block.type === "text") lines.push(`[${message.role}]\n${block.text}`);
      else if (block.type === "tool_use") lines.push(`[assistant called the tool ${block.name}]\n${JSON.stringify(block.input)}`);
      else lines.push(`[${block.isError ? "the tool refused" : "tool result"}]\n${block.content}`);
    }
  }
  return `${lines.join("\n\n")}\n\n[assistant]\nGive your next answer.`;
}

/**
 * Calls the models through the Claude Code command line, with the login the person already has there
 * (a subscription), and no API key. The command gets no tools of its own, no settings and no session:
 * it is used as a function from a prompt to an answer. Tools of the engine are carried as structured output.
 */
export class ClaudeCodeProvider implements Provider {
  readonly id = "claude-code";
  readonly capabilities: Capabilities = { structuredOutput: true, tools: true, promptCaching: false };
  private uses = 0;

  constructor(private readonly options: ClaudeCodeOptions = {}) {}

  async call(call: ProviderCall): Promise<ProviderResult> {
    const dir = tempFolder(join(tmpdir(), "sherpa-call-"));
    try {
      const system = [...call.system.map((p) => p.text), ...(call.tools ? [TOOL_RULES, describe(call.tools), ...(call.output ? [`Your final answer is a JSON object that follows this schema: ${JSON.stringify(call.output.schema)}`] : [])] : [])].join("\n\n");
      writeFileSync(join(dir, "system.txt"), system);
      const schema = call.tools ? toolSchema(call.tools) : call.output?.schema;
      const args = ["-p", "--model", call.model, "--tools", "", "--strict-mcp-config", "--disable-slash-commands", "--setting-sources", "", "--no-session-persistence", "--system-prompt-file", join(dir, "system.txt"), "--output-format", "json"];
      if (schema) args.push("--json-schema", JSON.stringify(schema));
      if (call.effort) args.push("--effort", call.effort);
      const out = await (this.options.run ?? ((a, stdin) => this.spawn(a, stdin, dir, call.timeoutMs)))(args, transcript(call.messages));
      return this.read(out, call);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }

  private read(out: string, call: ProviderCall): ProviderResult {
    let data: Record<string, any>;
    try {
      data = JSON.parse(out);
    } catch {
      throw new Error(`the command gave no JSON: ${out.slice(0, 300)}`);
    }
    const status = data["api_error_status"] as number | null | undefined;
    if (data["is_error"]) {
      const message = String(data["result"] ?? data["subtype"] ?? "error");
      if (status === 429 || status === 529 || (status !== null && status !== undefined && status >= 500) || /rate limit|overloaded|usage limit/i.test(message)) throw new ProviderUnavailable(message);
      throw new Error(`the command failed: ${message.slice(0, 500)}`);
    }
    const u = (data["usage"] ?? {}) as Record<string, number>;
    const usage = { input: u["input_tokens"] ?? 0, output: u["output_tokens"] ?? 0, cacheRead: u["cache_read_input_tokens"] ?? 0, cacheWrite: u["cache_creation_input_tokens"] ?? 0 };
    // The command reports no top-level model: it reports the usage of every model it used, by ID. The pinned one, when it is
    // among them, answered; helpers the command may call on its own (a smaller model) are not the answer.
    const used = Object.keys((data["modelUsage"] ?? {}) as Record<string, unknown>);
    const model = used.length === 0 ? undefined : used.includes(call.model) ? call.model : used[0];
    const reported = model ? { model } : {};
    const reason = data["stop_reason"] as string | undefined;
    if (reason === "refusal") return { ...reported, blocks: [], stop: "refusal", usage };
    if (reason === "max_tokens") return { ...reported, blocks: [], stop: "max_tokens", usage };
    const structured = data["structured_output"];
    if (call.tools) {
      const answer = structured as { action: string; tool: string; input: string; text: string } | undefined;
      if (!answer) throw new Error("the command gave no structured answer to a call with tools");
      if (answer.action === "tool") {
        let input: unknown;
        try {
          input = JSON.parse(answer.input || "{}");
        } catch {
          input = { $unparsed: answer.input };
        }
        return { ...reported, blocks: [{ type: "tool_use", id: `tu_${++this.uses}`, name: answer.tool, input }], stop: "tool_use", usage };
      }
      return { ...reported, blocks: [{ type: "text", text: answer.text }], stop: "end", usage };
    }
    const text = structured !== undefined && structured !== null ? JSON.stringify(structured) : String(data["result"] ?? "");
    return { ...reported, blocks: [{ type: "text", text }], stop: "end", usage };
  }

  private spawn(args: string[], stdin: string, cwd: string, timeoutMs = this.options.timeoutMs ?? 600000): Promise<string> {
    // The login of the command is used, never an API key that happens to be in the environment.
    const env = { ...process.env };
    for (const name of ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"]) delete env[name];
    return new Promise((resolve, reject) => {
      const child = spawn(this.options.command ?? "claude", args, { cwd, env, stdio: ["pipe", "pipe", "pipe"] });
      let out = "";
      let err = "";
      const timer = setTimeout(() => {
        child.kill();
        reject(new ProviderUnavailable(`the command did not answer in ${timeoutMs / 1000} s`));
      }, timeoutMs);
      child.stdout.on("data", (d) => (out += d));
      child.stderr.on("data", (d) => (err += d));
      child.on("error", (error) => {
        clearTimeout(timer);
        reject(new Error(`the command ${this.options.command ?? "claude"} could not start: ${error.message}`));
      });
      child.on("close", (code) => {
        clearTimeout(timer);
        if (out.trim().startsWith("{")) resolve(out);
        else reject(new Error(`the command ended with ${code}: ${(err || out).slice(0, 500)}`));
      });
      child.stdin.end(stdin);
    });
  }
}
