# 0113 Verify: deterministic checks block, AI checks advise

2026-12-13 · M13 · plan §M13; brief §Verify; study m13 §1.6, §3 question 8.

> **Amended by 0170.** The Result now counts the advisory findings of Verify and reports them as notes (`verify.advisory` in the Result object, a line in its words); they still block nothing. The "Limits" below no longer hold on that point.

**Decision.** Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

- Blocking: G2's deterministic layer on the draft (its error diagnostics), the draft's own scenarios in the interpreter (`scenario/fails`), the replay of its recorded operations (`ir/replay`).
- Advisory: the findings of G2's later layers, each with whether a program checked its evidence.
- In Spec mode a Verify that passes on a signed Behavior makes the Change `ready`; the Result refuses a Spec Change before it.
- In Code mode the checks on the code (C1–C3 and walks) stay the gate to Result; Verify is available and recorded.

**Limits.** Advisory findings are not counted against the Change and do not reach the Result packet.
