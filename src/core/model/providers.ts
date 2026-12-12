import type { Obj } from "../util.js";
import type { Provider } from "./types.js";

export type ProviderFactory = (settings: Obj, name: string) => Provider | Promise<Provider>;

const factories = new Map<string, ProviderFactory>([
  // The Claude API: an API key in ANTHROPIC_API_KEY, or a login of the ant command.
  ["anthropic", async () => new (await import("./anthropic.js")).AnthropicProvider()],
  // The Claude Code command line with its own login: a subscription, no API key.
  ["claude-code", async (settings) => new (await import("./claude-code.js")).ClaudeCodeProvider(settings)],
  // Any server that speaks the chat-completions protocol of OpenAI, local or hosted: its URL is in the settings.
  ["openai-compatible", async (settings, name) => new (await import("./openai-compatible.js")).OpenAICompatibleProvider(settings, undefined, name)],
]);

/**
 * Adds a provider adapter under a name the configuration can use, such as one for local models
 * behind an HTTP server. The adapter implements Provider and takes its settings from `providers.<name>`.
 */
export function registerProvider(name: string, factory: ProviderFactory): void {
  factories.set(name, factory);
}

export function providerNames(): string[] {
  return [...factories.keys()];
}

/** The resolvers made from a configuration: the providers a real run uses. A provider a test or a recording gives is not one. */
const configured = new WeakSet<object>();

/** Whether the provider of a runner is the configuration's: then G0 binds the calls it makes, group by group (0070). */
export function isConfigured(provider: unknown): boolean {
  return typeof provider === "function" && configured.has(provider);
}

/** Gives the provider of a name, made once, with the settings of the configuration. */
export function providerResolver(config: Obj): (name: string) => Promise<Provider> {
  const made = new Map<string, Promise<Provider>>();
  const resolve = (name: string): Promise<Provider> => {
    let provider = made.get(name);
    if (!provider) {
      // The settings may name the adapter, so that two servers of one kind have two names.
      const settings = ((config["providers"] as Obj | undefined)?.[name] as Obj | undefined) ?? {};
      const adapter = (settings["adapter"] as string | undefined) ?? name;
      const factory = factories.get(adapter);
      if (!factory) throw new Error(`the configuration names the provider ${name}${adapter === name ? "" : ` with the adapter ${adapter}`} and no adapter is registered under that name (known: ${providerNames().join(", ")})`);
      provider = Promise.resolve(factory(settings, name));
      made.set(name, provider);
    }
    return provider;
  };
  configured.add(resolve);
  return resolve;
}
