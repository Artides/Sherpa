# 0038 The risk-based review is built: one fresh reading by the high-risk reviewer, under the evidence rule

2026-12-11 · closing pass · replaces the stubs of G2 layer 4 and G3 layer 3

**Decision.**

- **When.** At G2 for a file whose `risk.level` is high, and at G3 for the code of such an IR. For any other file the layer passes with the note that it is not required, and no call is made.
- **What it reads.** At G2 the file with everything it requires. At G3 the IR, every generated source file of the IR on that target, and for a port the source files of the module people wrote, which is where the risk of an L4 port lives.
- **Who.** The role `highRiskReviewer` (Fable 5.2 in the sample), in a fresh context, told why the file is high risk. Its prompts (`review-risk-spec`, `review-risk-code`) name what to look for (concurrency, lifecycle, security, data, the contract of a port) and tell it not to repeat what the cheaper reviewers did.
- **What a finding is.** Element, area, source, a quote, a reason, and whether the reviewer calls it blocking. It blocks only when it says so **and** a program finds the quote in the source it names (and, at G2, the element in the file): the rule of 0012 for every model review. Anything else is advice in the packet of the person who approves. Findings go through the same rounds as the verifier's.
- **Lowering.** A developer may raise a level freely. When a version lowers the level of its last frozen version, the packet of G2 shows `lowered: {from, to}` to the approver, and a file that was high is still reviewed as high: lowering cannot skip the review it would remove.

**Rejected.** A review per unit: an L4 port's risk is in how the pieces meet, and the files are small. Letting the reviewer's word block alone: a model's opinion never fails a gate here.

**Limits.** Classification is still mostly declared: the only rule a program enforces is that a port is high risk. The other reasons of `risk.high` in the configuration (authentication, payments, personal data, offline sync, concurrency) are words an author writes, not something the engine detects.
