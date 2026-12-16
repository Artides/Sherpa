# 0196: A step that can be cancelled runs its programs through the adapter

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-H). A defect of the oracle found by the differential harness, fixed in the TypeScript engine with the tag `ts-oracle-2` (0194), together with 0195. Completes S7-R0-02 and S7-R0-05.

## Decision

`stoppableExec` (`src/core/generate/adapter.ts`) is the adapter's runner stopped by a signal. The two runners that a cancel can stop, a change session's (`cancellable`, `src/core/change/session.ts`) and the server's (`src/server/rpc.ts`), use it when they were given no runner of their own.

## Why

Both spawned the program themselves. In a test run, `SHERPA_TOOLS` and `SHERPA_EXEC_LOG` were ignored there: the harness's replay of a token flow through the CLI ran the real Xcode on the machine. The command's `env`, where a pack's secrets go, was not passed. And a program that could not start was described in Node's words, not the engine's (0191).

## Consequences

- Every program the engine runs is answered from `SHERPA_TOOLS` when it is set, and logged in `SHERPA_EXEC_LOG`.
- A cancellable command gets its `env`; a program that cannot start reads as any other (`could not start (<code>)`).
- A cancel during a run fails with "cancelled while <program> ran", on the server and in a change session alike.
