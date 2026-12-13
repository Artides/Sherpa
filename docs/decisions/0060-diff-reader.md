# 0060 The diff reader: questions only, in a context of its own, and its words in no other context

2026-12-13 · M8 · plan 2.4 step 1, §6.1; `docs/m8/study-m8.md` §1.2, questions 3 and 6.

**Context.** The plan asks for an agent that studies a hand edit and clarifies its intent by asking, without the code reaching the scenarios through the intent. The role `diffReader` existed in the config schema only; the scenario writer's context refused the words "diff reader", a check of words, not of content.

**Decision.**

- **The role.** `prompts/diff-reader.md`; `src/core/backport/reader.ts`, call label `diff.read:<CH-n>:<n>`, at most three reads per change. The sample pins it on Sonnet 5.5, medium effort. Its context, by program: the diff, the files it touches as they are now, the IR file it backports into, the semantics page, and the intent the change came with. In the blind arm of E1 (4.2, a) it gets the IR and the intent only.
- **Its answer.** At most five questions, each with two to four options, a default among them, the IR elements it is about and the lines of the diff it cites. A program keeps a question only when it is in words (`packet/language` with the IR's identifiers), is not written as a scenario, and has its default among its options. A refused question is reported and not sent back (question 6).
- **Isolation.** Every run of eight words of what the reader returned, less the runs already in the IR and the intent it was given, is kept by hash in the change's record. `refuseReaderContext` (`backport/context`) refuses any context of the scenario writer, the reviser and its repair, and the transcription of an expectation that holds one such run, before the call.
- **The answers** to the reader's questions stay in the change's record. They are interactions, never decisions of the log, so the authors never read them (question 3).

**Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160):** study questions 3 (answers in the record only) and 6 (a question out of words is dropped, with no retry).

**What was checked** (`test/backport.test.ts`). The reader sees the diff and the IR; the blind arm sees neither diff nor code. Questions out of words, with one option, with a foreign default, written as a scenario, or past five are refused, each with its reason. The scenario writer's context is refused when an intent carries the reader's words; the decision log holds the intent and no question or answer.

**Limits.** The check reads runs of words: a paraphrase of a question passes, as the plan says. How much of the code still reaches the IR through the questions is what E1 measures.
