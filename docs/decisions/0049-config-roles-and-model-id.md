# 0049 New roles and Change budgets in the configuration; the model that answered must be the pinned one

2026-12-12 · M6a · the configuration schema and the model ID check of the bilateral brief (`docs/review/6-spec-brief.md`, D3 and M6a)

**Decision.**

- **Roles.** The configuration schema accepts three optional roles: `irReviser` (used from M6a, 0048), `scenarioWriter` (M7) and `diffReader` (M8). A call for a role the configuration does not have fails with a message that says to add it and run G0 first. The seven roles of before stay required.
- **Budgets.** `budgets.change` holds the caps of one Change: `soft` and `hard`, required when the block is there, and `softHighRisk` and `hardHighRisk`. Nothing reads them before M8; the schema comes first so a project can state them.
- **The model ID check.** A provider may say which model answered (`ProviderResult.model`). The runner refuses an answer from another model than the pinned one (`model-mismatch`, not a pause: an alias that moved or a route elsewhere is not retried), and never caches it. A dated ID of the pinned model (`<id>-YYYYMMDD`) is the same model. The run log records `answeredBy` on every call, `null` when the provider does not say.
- **What each provider says.** `anthropic`: the `model` field of the response. `openai-compatible`: the `model` field of the response, when the server gives one. `claude-code`: the command (`claude -p --output-format json`) has no top-level `model` field; it reports `modelUsage`, keyed by model ID. Checked on this machine on 2026-12-11: a call pinned to `claude-haiku-5-5` gave `modelUsage` with the single key `claude-haiku-5-5`. The engine takes the pinned ID when it is among the keys (the command may use a smaller model of its own for helpers) and otherwise the first key, which is then refused. The limit: when the pinned model is among the keys, the engine cannot tell whether it wrote the answer or only a part of it.
