# 0183: One green light per flow; confirmations are answers; G1, G2 and G3 have no person's approval

**Status:** accepted, 2026-12-15 (S2-01, P-A, OD-3, T1). **Owner's choices of 2026-12-15:** flows only (no approval of G1, G2 or G3 outside a flow); the green light is one approval record; the sample's old records are rewritten to the new shape (OD-30).

## Decision

A flow asks a person for one approval: **the green light**, at the boundary between the specification and the code. Everything else a person says during a flow is a **recorded answer** (P-D): the interviewer's and the reader's questions, the intent, and two **confirmations**, of the brief and of the scenarios (what Behavior was). After the green light only programs run.

- **The green light.** `flow.greenLight {id, packet}`: a recorded act bound to the hash of the packet the person was shown (S1-12). It is the only file a flow writes to `.sherpa/approvals/`: `GL-<flow>-<n>.yaml`, `gate: GL`, `artifact: <flow>`, `packetHash`, the IR versions it freezes with their hashes (`irs`), the targets it generates, and who gave it and when (the git author, or a signature when the project signs, 0179). `n` counts the attempts of a flow (T1: a failure after the green light returns to iteration, and a new green light is asked). Giving it runs what the Result ran (S1-02, in a copy, swapped in whole): the freezes, the dependents, a token's edits, the person's code, generation on every target, G3, G4.
- **Confirmations.** `flow.confirm {id, packet}`: the person confirms the brief (after G1's programs pass) and the scenarios (what Behavior signed). A confirmation is a recorded answer bound to the packet's hash, kept in the flow's record (`confirmed`); the scenarios' confirmation locks them and enters the IR's decision log, as Behavior did. A correction is an answer, or a new intent. No approval record.
- **The gates.**
  - **G1** is programs only. The brief is ready for the IR writer when G1's programs pass and a flow confirmed the brief as it is now (its hash).
  - **G2**'s person layer becomes **green light**: it passes when a green-light record names the IR with its hash. A freeze writes the green light's ID in `frozen.approval`.
  - **G3** is programs only. Its verdict is a record of the engine, not of a person: `.sherpa/verdicts/G3-<artifact>-<code hash>.yaml`, with the code hash, the G3 packet's hash and the green light it was made under. G4's pipeline layer counts these verdicts.
  - **G5** (release) keeps its own act (T1).
- **Flows only.** `flow.approve`, `gate.approve` for G1, G2 and G3, and `ir.freeze` are removed; nothing outside a flow freezes an IR or approves code. `gate.approve` remains for G5. `gate.packet` and `gate.run` remain as reads and checks.
- **Removed with it** (OD-25 move 3, OD-30, no alias kept): the 21 deprecated `change.*` aliases and `sherpa change …` (0171), `tools.gradle`, `approvals.ratify`, the role parts of `approvers.*`, `e1.table`, `scripts/change.ts`, `scripts/e1.ts`, `lock migrate` if no format-1 lock exists outside history, and dead exports.
- **The sample** is rewritten to this shape on a copy, with the engine and no model call: green-light records for the flows that froze its versions, G3 verdicts for its code, `frozen.approval` naming the green lights. The hashes of its IR and code do not change.

## Why

P-A: one human green light per flow, proposed when the specification is high-confidence; findings and gaps become questions during iteration (S2-02, S2-03). T1: the brief, Behavior and the intent become recorded answers, G3 a program verdict; release keeps its act. Today a flow asks for up to five signed acts and a Result writes several approval records under one signature (C-10, S-5, J-13, J-14).

## Consequences

- The IDE's flow driver, inbox and packet drawer change: one green-light drawer; confirmations as questions (queue RQ).
- Tests that froze an IR or approved a gate directly drive a flow instead.
- The green light is proposed only when S2-06's criterion holds; until S2-06, when the flow has no open question and Verify passes.
