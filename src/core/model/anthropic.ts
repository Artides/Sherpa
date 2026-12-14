import Anthropic from "@anthropic-ai/sdk";
import { ProviderUnavailable, type Block, type Capabilities, type Message, type Provider, type ProviderCall, type ProviderResult, type StopReason } from "./types.js";

function content(message: Message): Anthropic.MessageParam["content"] {
  if (typeof message.content === "string") return message.content;
  // What the model returned goes back as it came, thinking blocks included.
  if (message.role === "assistant" && message.raw !== undefined) return message.raw as Anthropic.ContentBlockParam[];
  return message.content.map((block): Anthropic.ContentBlockParam => {
    if (block.type === "text") return { type: "text", text: block.text };
    if (block.type === "tool_use") return { type: "tool_use", id: block.id, name: block.name, input: block.input };
    return { type: "tool_result", tool_use_id: block.toolUseId, content: block.content, ...(block.isError ? { is_error: true } : {}) };
  });
}

const STOPS: Record<string, StopReason> = { end_turn: "end", stop_sequence: "end", tool_use: "tool_use", max_tokens: "max_tokens", refusal: "refusal" };

/**
 * The Anthropic adapter, on the official SDK. It sends no fallback model: a refusal comes back
 * as a refusal, because a run never changes model on its own.
 */
export class AnthropicProvider implements Provider {
  readonly id = "anthropic";
  readonly capabilities: Capabilities = { structuredOutput: true, tools: true, promptCaching: true };
  private readonly client: Anthropic;

  constructor(client?: Anthropic) {
    // Credentials come from the environment. The SDK tries a failed request again itself; what still fails reaches the engine.
    this.client = client ?? new Anthropic();
  }

  async call(call: ProviderCall): Promise<ProviderResult> {
    const outputConfig: Anthropic.OutputConfig = {
      ...(call.effort ? { effort: call.effort } : {}),
      ...(call.output ? { format: { type: "json_schema", schema: call.output.schema as Record<string, unknown> } } : {}),
    };
    const params: Anthropic.MessageCreateParamsNonStreaming = {
      model: call.model,
      max_tokens: call.maxTokens,
      system: call.system.map((part): Anthropic.TextBlockParam => ({ type: "text", text: part.text, ...(part.cache ? { cache_control: { type: "ephemeral" } } : {}) })),
      messages: call.messages.map((m) => ({ role: m.role, content: content(m) })),
      ...(call.tools ? { tools: call.tools.map((t): Anthropic.Tool => ({ name: t.name, description: t.description, input_schema: t.inputSchema as Anthropic.Tool.InputSchema, strict: true })) } : {}),
      ...(Object.keys(outputConfig).length > 0 ? { output_config: outputConfig } : {}),
    };
    let message: Anthropic.Message;
    try {
      // Streamed, so a long answer does not run into the HTTP timeout.
      message = await this.client.messages.stream(params).finalMessage();
    } catch (error) {
      if (error instanceof Anthropic.RateLimitError || error instanceof Anthropic.InternalServerError || error instanceof Anthropic.APIConnectionError) {
        const after = error instanceof Anthropic.APIConnectionError ? undefined : Number(error.headers?.get("retry-after"));
        throw new ProviderUnavailable(error.message, after !== undefined && Number.isFinite(after) && after > 0 ? after * 1000 : undefined);
      }
      throw error;
    }
    const blocks: Block[] = [];
    for (const block of message.content) {
      if (block.type === "text") blocks.push({ type: "text", text: block.text });
      else if (block.type === "tool_use") blocks.push({ type: "tool_use", id: block.id, name: block.name, input: block.input });
    }
    return {
      model: message.model,
      blocks,
      raw: message.content,
      stop: STOPS[message.stop_reason ?? "end_turn"] ?? "end",
      usage: {
        input: message.usage.input_tokens,
        output: message.usage.output_tokens,
        cacheRead: message.usage.cache_read_input_tokens ?? 0,
        cacheWrite: message.usage.cache_creation_input_tokens ?? 0,
      },
    };
  }
}
