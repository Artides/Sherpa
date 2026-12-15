# 0189: Before an edit is kept on one platform, sherpa proposes how every platform would do it

**Status:** accepted, 2026-12-15 (S2-07, P-G, OD-15, C-6). Builds on 0184 (a change asked of the reviser), 0187.

## Decision

- **When.** A code flow whose edit the frozen specification holds (status `neutral`: the checks on the code found nothing its scenarios see) gets one more step before its green light's packet: `cross-platform`. One model call (role `diffReader`, prompt `cross-platform.md`, label `cross.platform:<CH>`) reads the diff and says:
  - whether the edit adds something a user notices (`adds`);
  - the behaviour in platform-neutral words ("a light tactile feedback when a note is saved");
  - when the IR's vocabulary can say it, how the specification would say it, in words, and how each platform's code does it (the mapping each pack gives: `UIImpactFeedbackGenerator` on iOS, `HapticFeedbackConstants` on Android);
  - when it cannot, what is missing and the extension of a pack or the schema that would let it be said.
- **Nothing a user notices:** no question; the flow goes on as before.
- **A proposal is a question** (`by: crossplatform`, `XP-n`), answered with `flow.answer`:
  - `accept` (the default): the flow becomes a backport of the proposal. The IR is bumped to a draft if it was frozen, and the proposal is a change a person asked for on it (`g2.crossplatform:<CH>:<XP-n>`, 0184). The reviser writes it, then the checks on the code, Verify and the green light, as for any backport.
  - `refuse`: the edit stays on this platform only. The Result's fate is `platform-only`, reason `platform-quirk`.
- **A vocabulary gap is a question too:**
  - `keep` (the default): the edit stays on this platform only, and the extension is recorded in `.sherpa/followups/<CH>.yaml` for people to review. It is never applied: a pack or schema extension is a separate change that goes through G0 (§8.2).
  - `set aside`: the edit is not kept.
- **In a code flow, the reviser writes a change a person asked for before the checks on the code read the draft.**

## Limits

- Only the neutral route asks. The other ways a code flow becomes an exception (code of a non-feature file, several features, past the round limits) still go to the exception packet as before; they are listed for S4.
- The new prompt is a G0 artifact: G0 accepts it with the verifier's at S3-01. No real model has run it.
- The mapping is the model's words, not checked against the packs: the reviser and the checks on the code are what make it hold.
