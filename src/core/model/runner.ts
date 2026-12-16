import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { Ajv2020 } from "ajv/dist/2020.js";
import { Paths, appendLine, readLines, writeText } from "../store.js";
import { canonicalJson, hashOf, type Obj } from "../util.js";
import { blockedRoles } from "../eval/run.js";
import { isConfigured } from "./providers.js";
import { findLeaks } from "./redact.js";
import { ProviderUnavailable, RunStop, type Block, type Effort, type Message, type Part, type Provider, type ProviderCall, type ProviderResult, type RoleName, type ToolSpec, type Usage } from "./types.js";
import { clockNow } from "../clock.js";
import { schemaTexts } from "../messages.js";

export interface CallRequest {
  role: RoleName;
  label: string;
  system: Part[];
  messages: Message[];
  tools?: ToolSpec[];
  output?: { schema: object };
  /** What the cost counts against. */
  ir?: string;
  gate?: string;
}

export interface CallResult<T = unknown> {
  text: string;
  /** The structured answer, valid against the schema asked for. */
  output: T;
  toolCalls: { id: string; name: string; input: unknown }[];
  blocks: Block[];
  raw?: unknown;
  usage: Usage;
  costUsd: number;
  cached: boolean;
  /** The hash of what was asked (D3): with the provider, what the lock records of the call that wrote a file. */
  promptHash?: string;
  provider?: string;
}

export interface RunnerOptions {
  root: string;
  config: Obj;
  /** One provider for every role, or the provider of a name from the configuration. */
  provider: Provider | ((name: string) => Provider | Promise<Provider>);
  runId: string;
  now?: () => Date;
  sleep?: (ms: number) => Promise<void>;
  /** Told every entry of the run log as it is written. */
  onEvent?: (entry: Obj) => void;
  /** A cold run: no answer is taken from the call cache, and none is put there. */
  cold?: boolean;
  /** A person asked the run to stop (the server's rpc.cancel): no call starts after, and a call under way is not waited for. */
  signal?: AbortSignal;
}

/** A tool of the engine. `end` stops the loop after this answer: the engine has what it wanted. */
export type ToolAnswer = string | { content: string; end: true };
export type ToolHandler = (input: unknown) => ToolAnswer | Promise<ToolAnswer>;

const ajv = new Ajv2020({ allErrors: true, strict: false });

export function tokensOf(texts: readonly string[]): number {
  return Math.ceil(texts.reduce((sum, t) => sum + t.length, 0) / 4);
}

function textsOf(call: Pick<ProviderCall, "system" | "messages" | "tools">): string[] {
  const texts = call.system.map((p) => p.text);
  for (const message of call.messages) {
    if (typeof message.content === "string") texts.push(message.content);
    else for (const block of message.content) texts.push(block.type === "text" ? block.text : block.type === "tool_result" ? block.content : JSON.stringify(block.input));
  }
  for (const tool of call.tools ?? []) texts.push(tool.description);
  return texts;
}

/** The price of a call in US dollars, from the price list pinned in the configuration. */
export function costOf(prices: Obj, usage: Usage): number {
  const promptTokens = usage.input + usage.cacheRead + usage.cacheWrite;
  const long = prices["longPrompt"] as Obj | undefined;
  const list = long && promptTokens > long["aboveTokens"] ? long : prices;
  const input = list["inputPerMTok"] as number;
  const output = list["outputPerMTok"] as number;
  const read = list === prices && prices["cacheReadPerMTok"] !== undefined ? (prices["cacheReadPerMTok"] as number) : input * 0.1;
  const write = list === prices && prices["cacheWritePerMTok"] !== undefined ? (prices["cacheWritePerMTok"] as number) : input * 1.25;
  return (usage.input * input + usage.output * output + usage.cacheRead * read + usage.cacheWrite * write) / 1_000_000;
}

/**
 * The only way the engine calls a model. Before a call it checks that the model is pinned,
 * that the prompt carries no secret and that the budgets allow it; after it, it writes the run log.
 */
class TimedOut extends Error {}

/** The call's answer, or TimedOut once `ms` have passed (real time, whatever clock the run reads). */
function withTimeout<T>(work: Promise<T>, ms: number | undefined): Promise<T> {
  if (ms === undefined) return work;
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_, reject) => (timer = setTimeout(() => reject(new TimedOut()), ms)));
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}

class Aborted extends Error {}

/** Stops waiting for the work when the signal is aborted; the work itself may go on, and its answer is dropped. */
function withAbort<T>(work: Promise<T>, signal: AbortSignal | undefined): Promise<T> {
  if (!signal) return work;
  if (signal.aborted) return Promise.reject(new Aborted());
  let listener: (() => void) | undefined;
  const stopped = new Promise<never>((_, reject) => signal.addEventListener("abort", (listener = () => reject(new Aborted())), { once: true }));
  return Promise.race([work, stopped]).finally(() => signal.removeEventListener("abort", listener!));
}

/**
 * The output tokens of a role that sets none, by its effort (S0-05, J-22): thinking counts against them, so a higher effort
 * needs more room or its answers stop at max_tokens. A role that sets `maxTokens` keeps it.
 */
export const MAX_TOKENS_BY_EFFORT: Record<Effort, number> = { low: 4000, medium: 8000, high: 32000, xhigh: 64000, max: 64000 };

export function defaultMaxTokens(effort: Effort | undefined): number {
  return MAX_TOKENS_BY_EFFORT[effort ?? "medium"];
}

/** How a judge role samples (S0-05): N independent calls, and the rule that turns their flags into one review. */
export interface Sampling {
  samples: number;
  aggregate: "any" | "majority" | "k-of-n";
  /** For k-of-n: in how many samples a flag must be raised. */
  k?: number;
}

export class ModelRunner {
  private readonly paths: Paths;
  private readonly now: () => Date;
  private readonly sleep: (ms: number) => Promise<void>;
  private readonly spent = { run: 0, ir: new Map<string, number>(), gate: new Map<string, number>() };
  private blocked: Record<string, string[]> | undefined;
  /** The last call answered: what a tool that writes a file records as the call that wrote it. */
  lastCall: { role: string; promptHash: string; provider: string } | undefined;

  /** The run the calls of this runner belong to. */
  get runId(): string {
    return this.options.runId;
  }

  constructor(private readonly options: RunnerOptions) {
    this.paths = new Paths(options.root);
    this.now = options.now ?? (() => clockNow());
    this.sleep = options.sleep ?? ((ms) => new Promise((resolve) => setTimeout(resolve, ms)));
    for (const entry of readLines(this.logPath)) if (typeof entry["costUsd"] === "number") this.count(entry["costUsd"], entry["ir"], entry["gate"]);
  }

  get logPath(): string {
    return this.paths.run(this.options.runId);
  }

  get runCost(): number {
    return this.spent.run;
  }

  private count(cost: number, ir?: string, gate?: string): void {
    this.spent.run += cost;
    if (ir) this.spent.ir.set(ir, (this.spent.ir.get(ir) ?? 0) + cost);
    if (gate) this.spent.gate.set(`${gate}:${ir ?? ""}`, (this.spent.gate.get(`${gate}:${ir ?? ""}`) ?? 0) + cost);
  }

  private log(record: Obj): void {
    const entry = { at: this.now().toISOString(), run: this.options.runId, ...record };
    appendLine(this.logPath, entry);
    this.options.onEvent?.(entry);
  }

  /** Adds to the run log what the engine did besides calling models: a gate that ran, code that was generated. */
  record(record: Obj): void {
    this.log(record);
  }

  private stop(base: Obj, code: RunStop["code"], message: string, pause: boolean, extra: Obj = {}): never {
    this.log({ ...base, event: pause ? "paused" : "refused", reason: code, message, ...extra });
    throw new RunStop(code, message, pause);
  }

  /** The sampling of a role: one call and `any` unless the configuration says otherwise, which is the behaviour before S0-05. */
  sampling(roleName: string): Sampling {
    const role = ((this.options.config["roles"] as Obj | undefined)?.[roleName] ?? {}) as Obj;
    const samples = typeof role["samples"] === "number" ? (role["samples"] as number) : 1;
    const aggregate = (role["aggregate"] as Sampling["aggregate"] | undefined) ?? "any";
    return { samples, aggregate, ...(typeof role["k"] === "number" ? { k: role["k"] as number } : {}) };
  }

  async call<T = unknown>(request: CallRequest): Promise<CallResult<T>> {
    const { config } = this.options;
    const role = (config["roles"] as Obj)[request.role] as Obj | undefined;
    if (!role) throw new Error(`the configuration has no role ${request.role}: add it under roles, with a pinned model, and run "sherpa eval" before it is used`);
    const provider = typeof this.options.provider === "function" ? await this.options.provider((role["provider"] ?? config["provider"]) as string) : this.options.provider;
    const model = role["model"] as string;
    const prices = (config["models"] as Obj)[model] as Obj | undefined;
    const call: ProviderCall = {
      label: request.label,
      model,
      maxTokens: (role["maxTokens"] as number | undefined) ?? defaultMaxTokens(role["effort"] as Effort | undefined),
      ...(role["effort"] ? { effort: role["effort"] } : {}),
      system: request.system,
      messages: request.messages,
      ...(request.tools ? { tools: request.tools } : {}),
      ...(request.output ? { output: request.output } : {}),
      ...(role["timeoutMs"] ? { timeoutMs: role["timeoutMs"] as number } : {}),
    };
    const promptHash = hashOf({ system: call.system, messages: call.messages.map((m) => ({ role: m.role, content: m.content })), tools: call.tools, output: call.output, maxTokens: call.maxTokens, effort: call.effort });
    const base: Obj = { label: request.label, role: request.role, model, provider: provider.id, promptHash, ...(request.ir ? { ir: request.ir } : {}), ...(request.gate ? { gate: request.gate } : {}) };

    if (!prices) this.stop(base, "unpinned-model", `the model ${model} of the role ${request.role} is not one of the pinned models`, false);
    if (request.output && !provider.capabilities.structuredOutput) this.stop(base, "capability", `the provider ${provider.id} has no structured output`, false);
    if (request.tools && !provider.capabilities.tools) this.stop(base, "capability", `the provider ${provider.id} has no tools`, false);

    const texts = textsOf(call);
    const leaks = findLeaks(texts);
    if (leaks.length > 0) {
      const kinds = [...new Set(leaks.map((l) => l.kind))];
      this.stop(base, "redaction", `the prompt holds ${kinds.join(", ")}; the call was not made`, false, { leaks });
    }

    // A run a person cancelled stops before its next call, as a pause: what was answered is in the cache, and the same call resumes.
    if (this.options.signal?.aborted) this.stop(base, "cancelled", `the run was cancelled before the call ${request.label}`, true);

    callLog(request.role, call);
    const key = hashOf({ model, label: request.label, promptHash }).slice(7);
    const cachePath = this.paths.callCache(key);
    if (!this.options.cold && existsSync(cachePath)) {
      const result = JSON.parse(readFileSync(cachePath, "utf8")) as ProviderResult;
      this.log({ ...base, event: "call", answeredBy: result.model ?? null, cached: true, usage: result.usage, costUsd: 0, latencyMs: 0, toolCalls: toolNames(result.blocks), stop: result.stop });
      return this.finish<T>(request, base, result, 0, true);
    }

    // G0 by group (0070): a role whose group changed since the accepted baseline is not called for real until G0 ran again.
    if (isConfigured(this.options.provider)) {
      this.blocked ??= blockedRoles(this.options.root);
      const why = this.blocked[request.role];
      if (why) this.stop(base, "g0-blocked", `G0 has not measured the role ${request.role} as it is now: ${why.join(", ")} changed since the accepted baseline. Run "sherpa eval" and accept its result before the role is used`, false, { groups: why });
    }

    const budgets = config["budgets"] as Obj;
    const worst = costOf(prices!, { input: tokensOf(texts), output: call.maxTokens, cacheRead: 0, cacheWrite: 0 });
    const over = (
      [
        ["run", this.spent.run, budgets["run"]],
        ["ir", request.ir ? (this.spent.ir.get(request.ir) ?? 0) : 0, budgets["ir"]],
        ["gate", request.gate ? (this.spent.gate.get(`${request.gate}:${request.ir ?? ""}`) ?? 0) : 0, budgets["gate"]],
      ] as [string, number, number][]
    ).find(([scope, spent, limit]) => (scope === "run" || (scope === "ir" ? request.ir : request.gate)) && spent + worst > limit);
    if (over) this.stop(base, "budget", `the call could cost up to $${worst.toFixed(4)} and the ${over[0]} budget has $${(over[2] - over[1]).toFixed(4)} left of $${over[2]}`, true);

    const retries = ((config["limits"] as Obj)["providerRetries"] as number | undefined) ?? 3;
    let result: ProviderResult | undefined;
    const started = this.now().getTime();
    for (let attempt = 0; result === undefined; attempt++) {
      try {
        result = await withAbort(withTimeout(provider.call(call), call.timeoutMs), this.options.signal);
      } catch (error) {
        if (error instanceof Aborted) this.stop(base, "cancelled", `the run was cancelled during the call ${request.label}`, true);
        // A call that ran past the time of its role is refused, not tried again: the same call would take as long (0054).
        if (error instanceof TimedOut) this.stop(base, "timeout", `the call ${request.label} took more than ${call.timeoutMs! / 1000} s, the time of the role ${request.role}`, false, { timeoutMs: call.timeoutMs });
        if (!(error instanceof ProviderUnavailable)) throw error;
        if (attempt >= retries) this.stop(base, "provider-unavailable", `the provider ${provider.id} is unavailable after ${attempt + 1} tries: ${error.message}`, true);
        const wait = error.retryAfterMs ?? 1000 * 2 ** attempt;
        this.log({ ...base, event: "retry", attempt: attempt + 1, waitMs: wait, message: error.message });
        await this.sleep(wait);
      }
    }
    // An answer the runner takes is kept before anything else (S1-00): a run stopped after this point answers the call from the
    // cache when it runs again, and pays for it once. Only a stop in the instant between the answer and this write pays twice.
    // An answer it refuses (another model, a refusal, a cut answer, output off its schema) is never kept.
    if (!this.options.cold && this.takes(request, base, result)) writeText(cachePath, JSON.stringify(result));
    const costUsd = costOf(prices!, result.usage);
    this.count(costUsd, request.ir, request.gate);
    this.log({ ...base, event: "call", answeredBy: result.model ?? null, cached: false, usage: result.usage, costUsd, latencyMs: this.now().getTime() - started, toolCalls: toolNames(result.blocks), stop: result.stop });
    return this.finish<T>(request, base, result, costUsd, false);
  }

  /** Whether `finish` takes this answer: the same checks, without stopping. */
  private takes(request: CallRequest, base: Obj, result: ProviderResult): boolean {
    if (!byPinned(base, result) || result.stop === "refusal" || result.stop === "max_tokens") return false;
    if (!request.output || result.stop !== "end") return true;
    try {
      return ajv.compile(request.output.schema)(JSON.parse(result.blocks.flatMap((b) => (b.type === "text" ? [b.text] : [])).join(""))) === true;
    } catch {
      return false;
    }
  }

  private finish<T>(request: CallRequest, base: Obj, result: ProviderResult, costUsd: number, cached: boolean): CallResult<T> {
    const pinned = base["model"] as string;
    if (!byPinned(base, result)) {
      this.stop(base, "model-mismatch", `the call ${request.label} was answered by ${result.model}, and the role pins ${pinned}`, false, { answeredBy: result.model });
    }
    this.lastCall = { role: request.role, promptHash: base["promptHash"] as string, provider: base["provider"] as string };
    if (result.stop === "refusal") this.stop(base, "refusal", `the model refused the call ${request.label}`, false);
    if (result.stop === "max_tokens") this.stop(base, "truncated", `the answer to ${request.label} was cut at the token limit of the role`, false);
    const text = result.blocks.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("");
    const toolCalls = result.blocks.flatMap((b) => (b.type === "tool_use" ? [{ id: b.id, name: b.name, input: b.input }] : []));
    let output: unknown;
    if (request.output && result.stop === "end") {
      try {
        output = JSON.parse(text);
      } catch {
        this.stop(base, "output", `the answer to ${request.label} is not JSON`, false);
      }
      const validate = ajv.compile(request.output.schema);
      if (!validate(output)) this.stop(base, "output", `the answer to ${request.label} does not follow its schema: ${schemaTexts(validate.errors, "the answer")}`, false);
    }
    return { text, output: output as T, toolCalls, blocks: result.blocks, raw: result.raw, usage: result.usage, costUsd, cached, promptHash: base["promptHash"] as string, provider: base["provider"] as string };
  }

  /**
   * The agent loop of the engine: the model asks for tools, the engine runs them and answers, until the model ends.
   * A tool is an engine function; what it refuses, it refuses whatever the prompt says.
   */
  async loop<T = unknown>(request: CallRequest, handlers: Record<string, ToolHandler>, maxIterations: number): Promise<CallResult<T>> {
    const messages = [...request.messages];
    for (let i = 0; i < maxIterations; i++) {
      const result = await this.call<T>({ ...request, label: `${request.label}#${i + 1}`, messages });
      if (result.toolCalls.length === 0) return result;
      messages.push({ role: "assistant", content: result.blocks, raw: result.raw });
      const answers: Block[] = [];
      let ended = false;
      for (const use of result.toolCalls) {
        const handler = handlers[use.name];
        try {
          if (!handler) throw new Error(`there is no tool ${use.name}`);
          const answer = await handler(use.input);
          answers.push({ type: "tool_result", toolUseId: use.id, content: typeof answer === "string" ? answer : answer.content });
          if (typeof answer !== "string") ended = true;
        } catch (error) {
          answers.push({ type: "tool_result", toolUseId: use.id, content: error instanceof Error ? error.message : String(error), isError: true });
        }
        this.log({ event: "tool", label: request.label, tool: use.name, error: answers.at(-1)!.type === "tool_result" && (answers.at(-1) as { isError?: boolean }).isError === true });
      }
      if (ended) return result;
      messages.push({ role: "user", content: answers });
    }
    throw new RunStop("iterations", `the loop ${request.label} did not end in ${maxIterations} turns`, false);
  }
}

function toolNames(blocks: readonly Block[]): string[] {
  return blocks.flatMap((b) => (b.type === "tool_use" ? [b.name] : []));
}

/**
 * Whether the pinned model answered: an alias that moved, or a provider that routes elsewhere, is refused. A dated ID of the
 * pinned one (claude-x-y-20261001) is the same model. A provider that does not say is noted in the run log.
 */
function byPinned(base: Obj, result: ProviderResult): boolean {
  const pinned = base["model"] as string;
  return result.model === undefined || result.model === pinned || (result.model.startsWith(`${pinned}-`) && /^\d{8}$/.test(result.model.slice(pinned.length + 1)));
}

/**
 * The call capture (S7-R0-01): with `SHERPA_CALL_LOG=<file>`, every call the runner is about to make, cached or not, with
 * or without a recording, is one canonical-JSON line: what the prompt is, not only its hash. It lets the Rust engine prove
 * it builds every prompt the same, and it stays as a debugging facility.
 */
function callLog(role: string, call: ProviderCall): void {
  const file = process.env["SHERPA_CALL_LOG"];
  if (!file) return;
  const line = { label: call.label, role, model: call.model, ...(call.effort ? { effort: call.effort } : {}), maxTokens: call.maxTokens, system: call.system, messages: call.messages, ...(call.tools ? { tools: call.tools } : {}), ...(call.output ? { output: call.output } : {}) };
  appendFileSync(file, `${canonicalJson(line)}\n`);
}
