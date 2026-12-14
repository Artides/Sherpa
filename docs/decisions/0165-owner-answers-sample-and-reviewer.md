# 0165 The owner's answers on the sample's clarifications and the high-risk reviewer

2026-12-14 · integration · after report-m9 §9 (run 3).

- **The sample's clarifications** (`docs/m9/sample-freeze-proposal.md`) are approved as written. That covers all five:
  1. `InvalidNote` names the first invariant that fails, in the order written.
  2. A note's place in `list` is its last save that returned.
  3. A save ending in `Unavailable` changed nothing and has no later effect; a save that returned is kept when the app is closed or killed.
  4. A new ID differs from every stored one.
  5. A save cut short before it returns stored the whole note or nothing, with no later effect.

  The drafts stay under `docs/m9/proposal/`, checked on a copy. The freeze of `examples/notes` is signed with the real keys (a final follow-up). Until then the sample stays at its frozen version, and drift stays clean.
- **The high-risk reviewer** stays as it is. It is measured again once the sample is clarified and the suite has more high-risk cases: one high-risk file is too small a sample to remove a judge on. Its cost share (58% of the chain in run 3) is reported, not acted on.
