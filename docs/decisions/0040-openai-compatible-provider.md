# 0040 The adapter for local and other models speaks the chat-completions protocol

2026-12-11 · closing pass · the user chose the protocol

**Decision.** `openai-compatible` is a provider adapter for any server that speaks the chat-completions protocol of OpenAI. Its settings are under `providers.<name>`: `baseUrl`, `apiKeyEnv` (the name of an environment variable, never the key), `structuredOutput` (`json_schema`, `json_object` or `none`), `timeoutMs`. `providers.<name>.adapter` lets a project give any name to a server and say which adapter it speaks, so two servers of one kind can serve two roles.

- Structured answers are asked with `response_format` and the schema; for `json_object` the schema is also given in words. The engine validates every answer against its schema itself, as it does for every provider.
- Tools are sent as functions; tool calls and results are translated both ways.
- 429 and 5xx, and a server that does not answer, are `ProviderUnavailable`: the engine's own retries and pause apply. Any other refusal is an error with the server's words.
- It uses `fetch` of Node; no SDK is added.

**Verified.** Six tests against a local HTTP server that speaks the protocol. Against the Ollama on this machine only that the endpoint answers (a model that is not there gives the 404 the adapter reports); no local model is installed here, so no role has run on one.

**Limits.** Effort has no counterpart in the protocol and is not sent. Costs come from the prices in the configuration, which for a local model are zero. A model that ignores `json_schema` fails the engine's validation and is retried like any bad answer; whether a given local model can write an IR or a unit is for G0 to measure.
