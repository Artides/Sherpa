# 0177 Why a finding advises, samples per judge role, effort to max, project profiles in G0

2026-12-14 · branch `sherpa/followup` · S0-04, S0-05 and S0-19 of `docs/followup/plan.md`, batched because each touches `schemas/` (one G0 re-accept before any real run, N-5, §8.2); see 0173.

**S0-04 (J-1, J-15): why a finding did not block.** A stored finding may carry `advisoryWhy` and `merged`. They are recorded, never used to decide: behaviour is unchanged.
- `settle` computes them. A flag whose check never blocks is `by-design`. One that may block but whose evidence a program did not find is `evidence-not-found`, unless the judge says better: `element-not-own` (a rule or reviewer finding on an element that is not the file's own) or `author-flag` (the reviewer's own `blocking: false`). The first flag of an ID is still the one kept; each later one is counted in `merged`, and when a later one would have blocked an advisory first one, the kept finding says `merged`.
- One reason is added to the plan's list: `unmeasured`, set by `mergeFindings` when a judge no G0 case measures has its blocking finding turned into advice (0076). It is a real reason a finding does not block, and leaving it out would show such findings as blocking-by-evidence.
- Tests: `test/settle.test.ts` reproduces the audit's `settle-demo` cases, one per reason.

**S0-05 (J-10, J-22): effort, samples and aggregation per role, `maxTokens` by effort.**
- `effort` takes `xhigh` and `max` too, and both providers pass it on as given.
- `maxTokens` is optional. Unset, the effort sets it: low 4000, medium 8000, high 32000, xhigh 64000, max 64000 (`MAX_TOKENS_BY_EFFORT`). Thinking counts against the limit, so a higher effort with the old limits would stop at `max_tokens`. Every role of the sample sets `maxTokens`, so nothing changes there.
- A judge role may set `samples` (default 1) and `aggregate` (`any`, the default; `majority`; `k-of-n` with `k`). Every judge check goes through `judged()` (`src/core/gates/samples.ts`): G1's contradictions and traces, G2's fact, rule, coverage and trace checks, the high-risk reviewer, G3's verifier. With one sample it is the call as before, label and bytes. With N it makes N calls labelled `#s1`…`#sN`, each cached and replayable on its own, and keeps a flag ID raised in enough samples, as the first sample that raised it raised it. The probe keeps its own two readings and is not sampled.
- `samples`, `aggregate` and `k` are in the role's G0 group (`roleFingerprint`) and in the `models` group. Unset they add nothing to the hash, so today's fingerprints and baselines are unchanged.
- Using samples in production is §8 (experiments E1/E2); the committed verdict record that replays them on any machine is S3-05.

**S0-19 (OD-19, sherpa.md Appendix A #23): project profiles in G0's fingerprint.** The `profiles` group hashes the project's `.sherpa/profiles/` beside the engine's `profiles/` when the project has one; it is a shared group, so a change binds every role. A project with no profiles of its own (the sample) keeps its hash.

**IDE impact.** S0-04: `finding.list` and the stored findings gain `advisoryWhy` and `merged` (RQ-02). S0-05 and S0-19: none on the wire.
