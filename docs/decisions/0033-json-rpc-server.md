# 0033 The server: one method per use case, one event stream

2026-12-11 · proposed at M4

**Context.** The IDE will be a client of `sherpa serve` and nothing else. The server must expose every use case of the CLI and tell its clients what happens while a gate or a generation runs.

**Decision.**

- **Methods.** `src/server/rpc.ts` maps a method name to the same function of `src/core/api.ts` the CLI command calls (`gate.run`, `ir.freeze`, `generate.run`, …), with named parameters. `rpc.methods` lists them. A test reads the usage text of the CLI and fails when a command has no method or a method has no command.
- **Events.** Every client gets every event as a notification of the method `event`: `stage` (a call started, finished or failed), `finding` (found by a gate, or answered by a person), `approval`, and `log` (each entry of the run log as it is written: model calls with cost, retries, gates, generations).
- **Order.** Calls that change the project run one at a time in the order they came; calls that only read are answered at once.
- **Transports.** Standard input and output with one message per line, and WebSocket. The WebSocket side is written on `node:http` and `node:crypto` (RFC 6455, text frames, no extensions): the engine takes no dependency for it.
- **Who may connect.** The WebSocket server listens on 127.0.0.1 unless told otherwise, requires a token in the URL (random unless given), and refuses a browser origin that is not this machine. The engine acts on a repository with the rights of whoever started it, and any page open in a browser can try a local port.

**Errors.** The codes of JSON-RPC 2.0 for what is not a request; -32000 with the engine's words for what the engine refuses, with `data.stop` when a run stopped (budget, provider, redaction).

**Limits.** No interactive interview over the server: `interview.run` takes a fixture or the answers so far and returns the next question. No authentication beyond the token, no TLS: it is a server for one developer's machine. A long call cannot be cancelled.
