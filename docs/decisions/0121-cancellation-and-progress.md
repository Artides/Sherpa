# 0121 Cancellation and progress

2026-12-13 · M15 · study §1.4, question 3. Plan §M13 (`rpc.cancel` and `progress`) built here, because the IDE needs them first. Amends 0033 ("a long call cannot be cancelled") and 0054.

**Decision.**

- **IDs.** Every call gets a server ID, `c<n>`, which its events name as `call`. To the connection that made the call, they also carry `request`.
- **`rpc.cancel {id | call}`.** A queued call is taken out and never starts. A running call is aborted through an `AbortSignal`: `Session.signal` and `RunnerOptions.signal` (additive). The runner refuses its next call, and stops waiting for a provider call under way. It records a `paused` entry with reason `cancelled` (a new `StopCode`). The session's `Exec` is wrapped so that a tool run gets SIGTERM. The request answers `-32800` with `data: {cancelled, call, started, exit: 4}`, and its stage ends with phase `cancelled`. A call that returns after it was cancelled is answered as cancelled: the eval suite records each case's error and goes on.
- **A pause.** What was answered is in the call cache, so the same call resumes. Files written before the stop stay, as after a budget pause (question 3).
- **`progress`** for each entry the call writes to the run log: the model calls so far, their cost, the step.

**What was checked.** A G2 run cancelled at its first progress event makes exactly one model call, answers `-32800` (started), and ends its stage `cancelled` with exit 4. A queued call cancelled before its turn never starts. The same gate run again goes on to `needs-human`. Over stdio, a `generate.run` cancelled at its first model call ends `cancelled`, and the next one runs to the end (`test/ide-client.test.ts`).

**Limits.** Program work between model calls (mutants, walks, the interpreter) is not interrupted. A provider whose call cannot be stopped may finish on its own after the server answered.

**Amended at M13's merge** (same day). One mechanism for both: `rpc.cancel` aborts the call's `AbortSignal`, which M13's steps read between their parts and pass to their tool runs (`ChangeCancelled` is a cancellation: `-32800`, exit 4). M13's `Steps` tell each part through the session's `onEvent`; the server turns that entry into its own `progress` event, with M13's fields (`change`, `step`, `done`, `of`, `what`, `at`) beside `call`, `method`, `calls` and `costUsd`. The server sets no `onProgress`, so a part is told once. The command line sets `onProgress` on stderr, and Ctrl-C aborts the signal of a long Change step.
