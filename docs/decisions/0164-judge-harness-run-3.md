# 0164 The judge harness for run 3

2026-12-13 · stream `s/judges-calibration` · report-m9 §8.4; amends 0108.

- **A rename touches ID positions only.** `renamed()` now edits the parsed document: every scalar is renamed (whole words) except the values of prose keys (`title`, `description`, `rationale`, `statement`, `reason`, `summary`, `note`, `excerpt`, `intent`). A variant whose prose is not word for word the original's is dropped. Run 2's port variants that rewrote "always ready" into "always readyItem" cannot occur again.
- **Per-file false blocks.** The sound set stays as in run 2 (16 variants taken in turn, so run 3 compares with run 2), and the summary adds `falseBlocksByFile`, so that one file's five variants do not count as five causes.
- **Cost per judge.** Every reading sums its calls by role (`verifier`, `probe`, `risk`): `costByJudge`.
- **Each call's own flag.** Since 0161 every guess holds the freeze, so "blocked" and "found" count every guess. The harness also reports run 2's reading (`foundOwnFlag`, `falseBlocksOwnFlag`, `stableOwnFlag`): a guess counts there only when one of the probe's calls marked it blocking. The details give each guess's counts (`raised r/c, blocking b`).
- Not done: the third kind of variant (scenarios rewritten with the same observations). It stays a follow-up.

The blind rule of 0108 is unchanged: held-out cases are counted, never printed.
