# 0175 The eleven audit tests run in the suite, as expected failures

2026-12-14 · branch `sherpa/followup` · S0-02 of `docs/followup/plan.md` (Appendix C); see 0173.

**Decision.** `test/audit/correctness.test.ts` is the correctness audit's test file (`docs/followup/audit/correctness.test.ts`, kept unchanged as the historical artefact), adopted as Appendix C says:
- every test is `it.fails`, with a comment naming the work item that fixes it (S1-01/S1-02, S1-03, S1-05, S1-06, S1-07, S1-08, S1-09, S1-10, S1-11). `it.fails` passes while the behaviour is still wrong and fails once it is right, so the fixing commit must flip it to `it`; `it.skip` is not used, since a skipped test never says when it starts passing;
- titles and log lines carry the finding's ID first and the audit's test ID after it (`C-6 (audit test C-4)`, `[C-6 (C-4)]`);
- the two C-1 tests are rewritten for P-C (no roles). The audit's premise was a role the signer lacks. Each now asserts that a flow by any person (today, a person with only the iOS platform-expert role) applies fully, and that the same flow with the second target failing while the Result applies changes nothing in `generated/`, `.sherpa/approvals/` or `.sherpa/ir/`. The failure is injected through the session's tools, for Android in the project itself, after the packet is staged.

**Observed at adoption (2026-12-14, 307 s on macOS):** 11 expected failures, each with the state Appendix C records. The rewritten C-1 tests show the role refusal after Android was already regenerated, and a Result with the injected failure leaving 42 (token) and 64 (backport) files changed, frozen versions and G2 approvals included: the half-apply of C-1 and C-15.

**Later.** S1-17 makes signing optional: the tests then run with `signing: none`. S2-01 replaces the Result by the green light: the acts they drive change, not what they assert (Appendix C step 4). The upstream `it.skip` at `test/change.test.ts:572` is flipped with C-9 in S1-11.
