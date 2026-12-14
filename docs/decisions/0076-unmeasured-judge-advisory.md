# 0076 A judge no G0 case measures blocks nothing

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.8, the plan's negative test "a role without a G0 case produces no blocking findings".

**Context.** A finding blocks a gate when a program verified its evidence. Whether the judge that raised it is any good is G0's question; a judge G0 has never measured should not hold a gate shut.

**Decision.** In `mergeFindings`, a blocking finding of a layer whose judge has no G0 case (`judgeKind`: the probe layer is measured by `probe` cases, risk by `risk`, the verifier at G3 by `skill`, elsewhere by `verifier`) is made advisory before it is stored. It still goes to the person who approves.

**What was checked.** With the verifier's cases taken away, a verified breach of a team rule at G2 is advisory and the verifier's layer passes. With the engine's suite as it is (every judging kind has a case) nothing changes.

**Limits.** A case of the kind counts, whatever its result: whether it passed is P7's and Q6's question, not the gate's.
