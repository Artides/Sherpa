# 0210: the M8 and SP-D review stops are waived; M9 is built on the recommended answers

**Status:** taken by the owner, 2026-12-18. Changes plan §5 (the stops after M8 and at SP-D) for this pass only.

## Decision

The owner waived two review stops of the plan:

1. **The M8 stop.** M8 is finished and committed without waiting for the owner's review of the spec readings its parts chose.
2. **The SP-D stop.** Spec files 14–16 are drafted with a recommended answer for every open question, and those answers are taken as accepted for building M9.

M9 (protocol, server, CLI) is then built in the same pass. Later the same night the owner also gave the go-ahead for **shadow run 2** (real Xcode and Gradle builds and tests on a scratch copy of Lend, no model call) and for M10, so the M9→M10 stop is waived too. The next stop is **before M11** (the one real model run), where the owner reviews M8, SP-D, M9 and M10 together.

## Conditions the owner accepted with the waiver

- **The server is local only.** It listens on a file socket on the developer's machine, opens no network port, and nothing outside the machine can reach it. A network-reachable server, with authentication, would be a new decision.
- **Dependent IRs bumped by a provider's version change run the G2 judges** before they freeze under the same green light, not the G2 programs alone (reverses M8 part 2's reading 6). This costs model calls; it closes a gap in the quality gate.
- **A rename still calls models at staging** (G3 judges and the implementer on the renamed units). Kept as is; reported for review.

## Consequences

- Every spec reading of M8 and every SP-D recommendation stays reversible. The M8 report lists them, with the three points above at the top, for review before M10.
- If the owner reverses one, the rework lands in M9's thin layer or in the flow code; no IR or generated code produced so far depends on it.
- Unchanged: no push, no merge, no real model call, no Xcode or Gradle; tests use stand-ins and recordings only.

**Amended 2026-12-18 (owner):** this session stopped after M9, not before M11. The branch is pushed and the work is handed to a teammate (`docs/rewrite/HANDOFF.md`). Shadow run 2's go-ahead was not used here; whoever runs M10 confirms it with the owner first. Decision 0211 adds M10R before M11; the owner's review of M8–M10 happens in M10R's packet.
