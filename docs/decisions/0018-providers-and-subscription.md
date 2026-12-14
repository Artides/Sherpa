# 0018 Providers by name; the Claude Code login as one of them

2026-12-10 · decided at M2 (answer of the developer: no Claude API for now, use the subscription, keep local and cloud models possible)

- The configuration names a provider (`provider`), may give each role its own (`roles.<role>.provider`), and holds the settings of each under `providers.<name>`. The name is free: the core keeps a registry (`registerProvider`), and an adapter is anything that implements `Provider`.
- Built in: `anthropic` (the Claude API, by API key or login), `claude-code` (the `claude` command with its own login: a subscription, no key) and `recorded` (a replay, by `SHERPA_RECORDING`).
- `claude-code` runs `claude -p` once per call, with no tools, no settings, no MCP servers and no session, and with API keys removed from the child's environment. Structured output goes through `--json-schema`. The engine's tools are given to the model as structured output: one tool call or the final answer per call, the conversation replayed as text each time. The engine still runs every tool.
- Cost with this provider is counted in tokens at the API prices of the configuration: an equivalent, not a bill.
- Not built: an adapter for local models or for other clouds. The interface and the configuration take one without a change to the core.
- Limits: no prompt caching, and a repair loop resends the whole conversation at each turn.
