# 0120 The protocol of the server, 1.0: a handshake, a method table that describes itself, the document made from it

2026-12-13 · M15 · `docs/m15/study-m15.md` §1.1–§1.3, §1.10, questions 1, 8 and 9. Amends 0033.

**Context.** The IDE is a client of `sherpa serve` and nothing else (0033). Its owner starts building it on this server, so it needs a contract that is versioned, complete and written down.

**Decision.**

- **Version.** `PROTOCOL = "1.0.0"` in `src/server/rpc.ts`. A minor version adds methods, events, optional parameters or result fields. A major version removes or changes them.
- **Handshake.** Every connection a transport opens, stdio included, says `rpc.hello {protocol}` first. A call before it gets `-32002`. The server takes a client of the same major version and of a minor version at most its own; any other gets `-32003` with `data.server`. The answer names the protocol, the engine's version, the root, the methods, the events, the reserved names and the capabilities (`cancel`, `progress`, `versions`, `signing`, `watchSeconds`). `events` limits the event types the connection receives. A caller in the same process (`RpcServer.handle`) is trusted and need not say hello.
- **The table.** Each method has a `doc`, the `cli` line it mirrors, typed `params`, a `result`, an `exit` rule, and the flags `reads`, `long`, `signs` and `base`. Parameters are checked from the table before the handler runs. A missing parameter, a wrong type, a value outside the allowed ones or an unknown parameter gets `-32602`. Path parameters are resolved against the root. `rpc.describe` returns the table as data. The parity test of 0033 still holds: every method but the four of the protocol itself (`rpc.hello`, `rpc.methods`, `rpc.describe`, `rpc.cancel`) has a command.
- **The document.** `docs/protocol.md` has hand-written sections (transport, handshake, the queue, cancellation, signing, examples) and generated ones (methods, events, errors, reserved names). `scripts/protocol.ts` writes the generated sections from the table, and `test/protocol.test.ts` fails when they differ.
- **Exit codes.** Every error carries `data.exit`, the CLI's exit code. Every finished stage carries `exit`, from the method's rule. Errors: `-32001` conflict (5), `-32002` hello first (2), `-32003` protocol (2), `-32004` remote signing (5), `-32800` cancelled (4), plus JSON-RPC's own codes (2) and `-32000` for the engine (1; 3, 4 or 5 according to `data`).
- **Authentication.** The token of 0033 may also come as `Authorization: Bearer`. `serve --token-file <file>` writes the URL and the token with mode 0600.

**Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160):** study questions 1 to 10, each with its recommended option:
1. the handshake is mandatory on every connection;
2. signing stays on the server's machine, and a detached flow waits for a minor version (0123);
3. a cancellation is a pause (0121);
4. one queue plus optional `base` versions, with no locks (0122);
5. G3 by policy is not in M15 (0126);
6. `ir.rename` renames top-level elements only (0124);
7. `file.read` reads the root but `.git/` and the cache (0124);
8. unknown parameters are refused;
9. `exit` is carried on stages and errors;
10. the periodic check runs every 30 s (0125).

**What was checked** (`test/ide.test.ts`, `test/server.test.ts`, `test/protocol.test.ts`). A call before hello, a major version 2 and a minor version 1.9 are refused; hello names the reserved names; `rpc.describe` equals the table; an unknown parameter and the reserved `change` are refused; the stdio and WebSocket transports and the `serve` command say hello first; the document matches the table.

**Limits.** The exit rules are written twice, in the CLI and in the table; they are read from the same results, but no test runs both on every method.
