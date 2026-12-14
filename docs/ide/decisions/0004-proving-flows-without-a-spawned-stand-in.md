# 0004: Flows to `done` are proven on recorded sessions and FakeEngine until the engine can run stand-ins

**Status:** accepted, 2026-12-14: the owner chose option A in the answer to the plan's section 0.3.

## Context

The plan asks to prove flows A and B to `done` against a real `sherpa serve` with `SHERPA_RECORDING`. A spawned server
uses the real Xcode and Gradle (the stand-ins exist only in-process, `session.exec`), and the sample's recording does not
cover flow B; the engine's own flow B test computes the `g2.probe` answer on the copy. See follow-up F-10.

## Decision

- The IDE asks the engine for a way to run stand-in tools from a spawned `serve` and for recordings of flow B (F-10).
- Until then: the **live suite** (real `sherpa serve` on a copy, `SHERPA_HOME` isolated) covers what a spawned server can do
  with no model beyond the sample's recording and no platform tool; the **flows to `done`** are proven against `FakeEngine`
  scripts written from the protocol and from the call sequence of the engine's own `test/ide-client.test.ts`. A recorded
  session needs a server that reaches `done`, so recorded sessions of whole flows wait for F-10. Each acceptance check that
  rests on a script says so in its report: a script proves the IDE follows the protocol, not that the engine and the IDE
  agree.
- The IDE does not import the engine's `test/support/` or construct `RpcServer` itself (plan 0.2.2).

## Alternatives refused

- **A launcher in `ide/` that builds `RpcServer` with the engine's stand-ins** (option B): works today, but reads engine
  internals, which the plan forbids.
- **Real Xcode and Gradle on macOS with new recordings** (option C): needs real model calls and runs on one platform only.
