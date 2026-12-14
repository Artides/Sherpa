# 0014 The model layer

2026-12-10 · proposed at M1

- A `Provider` has an ID, capabilities and one `call`. Two exist: `anthropic` (official SDK, pinned exactly) and `recorded` (answers by call label, for tests and demos).
- The `ModelRunner` owns everything else: it refuses a model that is not pinned in the configuration, redacts (a prompt with a secret or personal data is blocked and logged without it), checks the budgets of run, IR and gate before the call and pauses when one cannot cover it, retries an unavailable provider with backoff and then pauses, validates a structured answer against the real JSON Schema, logs every call as a JSONL line (model, prompt hash, tokens, cost, latency, tool calls), and runs the tool loop itself.
- **No fallback model.** The API's server-side `fallbacks` and the SDK's refusal middleware are not used: a run never changes model without G0. A refusal is an error of the call.
- **Call cache.** A call with the same model, prompt and schema is answered from `.sherpa/cache/calls` at no cost. This is what makes a crashed run resume without paying twice. The cache is per machine and ignored by git.
- **Structured output.** The request carries a simple wire schema (no recursion, `oneOf` or `not`); the answer is then validated with the full schema.
- **External content** enters a prompt only inside `<data source hash>` elements, with a system rule that text inside them is never an instruction.

Not verified: the Anthropic adapter compiles and was never run against the API. Prices in the sample configuration come from a table cached on 2026-11-03.
