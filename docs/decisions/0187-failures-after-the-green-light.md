# 0187: After the green light only programs run; what fails returns the flow to iteration as a question

**Status:** accepted, 2026-12-15 (S2-05, P-A, T1, T2, C-10). Builds on 0183 (one green light), 0184 (judges' questions), 0186 (no open question at the packet).

## Decision

- **Programs only.** After the green light no person acts: IRs freeze, both targets are written, G3 and G4 run, and each G3 records a program verdict (`.sherpa/verdicts/`) that names the flow and its green light. There is no G3 approval, and `hand.decide` is never asked of a flow.
- **What fails, asks.** A program that fails while the green light's packet is staged, or while it is applied (generation, a build, a test, a layer of G3 or G4, code that no longer matches what was staged), changes nothing in the project (S1-02). The flow gets a question (`by: failure`, `F-n`) that says what failed and asks what should change:
  - `spec`: the specification. The failure becomes a finding a person upheld on the flow's draft (`g2.after:<CH>:<F-n>`). The reviser revises the draft with it, Verify checks it, and a new packet is staged.
  - `hand`: the code people own. The flow waits (`unblock`) until the person changes it and runs `flow.next`, which stages the packet again.
  - `pack`: the pack. The flow waits the same way, for the pack's owners.
  The engine proposes one as the default, from what failed. It is answered with `flow.answer`, and the answer names the fix by its first word.
- **Code people own (T2).** When the new code would rewrite a file a person owns (an escalation, 0090), the staging stops in its copy and asks one question per file: `keep` (my code stays; the specification changes, as `spec`), `accept` (the regenerated code replaces mine; the next staging, and the apply, take it in their copy, recorded with the person's answer rather than a second signature) or `adapt` (I change my code, then `flow.next`). An `outside` escalation has no `keep`, as before.
- **What is not a program's failure** goes on as it was: a refusal (`Refused`, exit 5), a cancellation, a base that moved, or a packet that changed before the green light (`packet/stale`).

## Limits

- The proposed default is a guess from the failure's words; the person chooses.
- `hand.decide` stays as a method for escalations raised outside a flow (a `generate run` by hand); no flow asks for it.
- A `spec` answer on a flow with no draft (a backport whose draft was already frozen) is refused: the person answers `hand` or `pack`.
