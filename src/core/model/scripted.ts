import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parse, stringify } from "yaml";
import { ProviderUnavailable, type Block, type Capabilities, type Provider, type ProviderCall, type ProviderResult, type StopReason, type Usage } from "./types.js";

export interface ScriptedAnswer {
  /** The label of the call it answers. A label ending in `*` answers every call that starts with it. */
  label: string;
  /** A structured answer. */
  output?: unknown;
  text?: string;
  toolCalls?: { name: string; input: unknown }[];
  stop?: StopReason;
  /** Fail this many times as an unavailable provider before answering. */
  unavailable?: number;
  usage?: Partial<Usage>;
  /** Answer any number of calls instead of one. */
  repeat?: boolean;
  /** The model the answer says it came from; absent, the provider does not say. */
  model?: string;
}

/**
 * A provider that answers from a script, by the label of the call. For tests and for replaying
 * a recorded run without a model. A call with no answer fails: nothing is made up.
 */
export class ScriptedProvider implements Provider {
  readonly id = "recorded";
  readonly capabilities: Capabilities = { structuredOutput: true, tools: true, promptCaching: false };
  /** Every call received, in order. */
  readonly calls: ProviderCall[] = [];
  /** Every answer given, in order: what a recording of this run holds. */
  readonly served: ScriptedAnswer[] = [];
  private readonly pending: ScriptedAnswer[];

  /** `respond` answers the calls the script has no answer for; a stand-in for a model in tests. */
  constructor(
    answers: readonly ScriptedAnswer[],
    private readonly respond?: (call: ProviderCall) => ScriptedAnswer | undefined,
  ) {
    this.pending = answers.map((a) => ({ ...a }));
  }

  static fromFile(path: string): ScriptedProvider {
    const data = parse(readFileSync(path, "utf8")) as { answers: ScriptedAnswer[] };
    return new ScriptedProvider(data.answers ?? []);
  }

  /** The labels of the answers no call asked for. */
  get unused(): string[] {
    return this.pending.filter((a) => !a.repeat).map((a) => a.label);
  }

  async call(call: ProviderCall): Promise<ProviderResult> {
    this.calls.push(call);
    const index = this.pending.findIndex((a) => (a.label.endsWith("*") ? call.label.startsWith(a.label.slice(0, -1)) : a.label === call.label));
    const answer = this.pending[index] ?? this.respond?.(call);
    if (!answer) throw new Error(`the recording has no answer for the call ${call.label}`);
    if (answer.unavailable && answer.unavailable > 0) {
      answer.unavailable--;
      throw new ProviderUnavailable("the recording says the provider is unavailable", 0);
    }
    if (index >= 0 && !answer.repeat) this.pending.splice(index, 1);
    this.served.push({ label: call.label, ...(answer.output !== undefined ? { output: answer.output } : {}), ...(answer.text !== undefined ? { text: answer.text } : {}), ...(answer.toolCalls ? { toolCalls: answer.toolCalls } : {}) });
    recordServed(this.served.at(-1)!);
    const blocks: Block[] = [];
    const text = answer.output !== undefined ? JSON.stringify(answer.output) : answer.text;
    if (text !== undefined) blocks.push({ type: "text", text });
    (answer.toolCalls ?? []).forEach((t, i) => blocks.push({ type: "tool_use", id: `${call.label}/${this.calls.length}/${i}`, name: t.name, input: t.input }));
    const prompt = call.system.reduce((n, p) => n + p.text.length, 0) + JSON.stringify(call.messages).length;
    return {
      ...(answer.model ? { model: answer.model } : {}),
      blocks,
      stop: answer.stop ?? (answer.toolCalls?.length ? "tool_use" : "end"),
      usage: { input: Math.ceil(prompt / 4), output: Math.ceil((text ?? "").length / 4), cacheRead: 0, cacheWrite: 0, ...answer.usage },
    };
  }
}

/** With `SHERPA_RECORD_SERVED=<folder>`, appends an answer served to `<folder>/recording.yaml` (S7-R0-03, 0190). */
function recordServed(answer: ScriptedAnswer): void {
  const dir = process.env["SHERPA_RECORD_SERVED"];
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  const path = join(dir, "recording.yaml");
  const data = (existsSync(path) ? (parse(readFileSync(path, "utf8")) as { answers: ScriptedAnswer[] }) : undefined) ?? { answers: [] };
  data.answers.push(answer);
  writeFileSync(path, stringify(data, { lineWidth: 0 }));
}
