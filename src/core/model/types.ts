export type RoleName = "interviewer" | "irWriter" | "verifier" | "implementerProxy" | "implementer" | "escalationImplementer" | "highRiskReviewer" | "irReviser" | "scenarioWriter" | "diffReader";

/** A piece of the system prompt. `cache` marks the end of a stable prefix worth caching. */
export interface Part {
  text: string;
  cache?: boolean;
}

export interface ToolSpec {
  name: string;
  description: string;
  inputSchema: object;
}

export type Block =
  | { type: "text"; text: string }
  | { type: "tool_use"; id: string; name: string; input: unknown }
  | { type: "tool_result"; toolUseId: string; content: string; isError?: boolean };

export type Message =
  | { role: "user"; content: string | Block[] }
  /** `raw` is what the provider returned, sent back unchanged on the next turn. */
  | { role: "assistant"; content: Block[]; raw?: unknown };

export interface Usage {
  input: number;
  output: number;
  cacheRead: number;
  cacheWrite: number;
}

export type StopReason = "end" | "tool_use" | "max_tokens" | "refusal";

/** How hard the model thinks (S0-05): `xhigh` and `max` as the providers name them. */
export type Effort = "low" | "medium" | "high" | "xhigh" | "max";

export interface ProviderCall {
  /** What the call is for, such as `g2.rule:notes.feature:TR-1`. Stable across runs. */
  label: string;
  model: string;
  maxTokens: number;
  effort?: Effort;
  system: Part[];
  messages: Message[];
  tools?: ToolSpec[];
  /** The JSON Schema the answer must follow. Inside the subset every provider supports: no recursion, no oneOf, no not. */
  output?: { schema: object };
  /** How long the call may take, from `roles.<role>.timeoutMs`. The runner gives up after it; a provider may stop its work then. */
  timeoutMs?: number;
}

export interface ProviderResult {
  /** The ID of the model that answered, as the provider reports it. Absent when the provider does not say. */
  model?: string;
  blocks: Block[];
  raw?: unknown;
  stop: StopReason;
  usage: Usage;
}

export interface Capabilities {
  structuredOutput: boolean;
  tools: boolean;
  promptCaching: boolean;
}

/** One provider of models. An adapter translates; it takes no decision the engine should take. */
export interface Provider {
  readonly id: string;
  readonly capabilities: Capabilities;
  call(call: ProviderCall): Promise<ProviderResult>;
}

/** The provider is down or limits the rate. The engine waits and tries again, then pauses. */
export class ProviderUnavailable extends Error {
  constructor(
    message: string,
    readonly retryAfterMs?: number,
  ) {
    super(message);
  }
}

export type StopCode = "unpinned-model" | "model-mismatch" | "redaction" | "budget" | "provider-unavailable" | "refusal" | "truncated" | "output" | "capability" | "iterations" | "timeout" | "g0-blocked" | "cancelled";

/** A model call the engine refused or could not finish. `pause` says the run can resume later as it is. */
export class RunStop extends Error {
  constructor(
    readonly code: StopCode,
    message: string,
    readonly pause = false,
  ) {
    super(message);
  }
}
