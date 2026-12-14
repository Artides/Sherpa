# 0062 The loop of 2.4: a change's record, the intent in the person's words, C1, and Behavior that locks

2026-12-13 · M8 · plan 2.4 steps 2–4 and 7, R8; study §1.1, §1.3, §1.4, §1.6, questions 1, 2, 5, 7, 8, 9, 10.

> **Amended, by what the code does (2026-12-14, `docs/sherpa.md` Appendix A, item 7).** Past a cap the step stops with exit 3 and a `waiting` event, not a pause (exit 4). Before the diff reader, the scenario writer and the reviser the code reads `budgets.change.soft` and `hard` only, never the high-risk pair; 0114's check before Verify and the Result reads the high-risk pair for a high-risk IR. Whether the early steps should read the high-risk pair too is left to the owner.

**Decision.**

- **The record of a change**, `.sherpa/changes/<CH-n>.yaml`, the diff beside it; written by the engine only (`src/core/backport/`). It holds the target, the feature it backports into (from the lock's units of the edited files), the reads, the questions with their answers, the intent, the rounds (proposals, the scenarios kept and dropped, the Behavior signature, revisions, checks, divergence groups), the status and the outcome. M13 makes it the Change (question 8). A change whose code is not one feature's goes straight to an exception packet (question 10).
- **The intent** (`changeIntent`): refused with `intent/copied` when it shares a run of eight words with the reader's output outside a quotation of a question it asked. Accepted, it is a signed decision of the IR's log (`side: spec`, `change: CH-n`), and a quotation of the reader is replaced by "[the question]" in that decision and in what the scenario writer reads (question 1). `--neutral` says the person means no change a user could see.
- **Scenarios and C1** (`changeScenarios`): the scenario writer proposes in a copy of the project; a new scenario that passes on the last frozen version is `scenario/not-discriminating` and is left out. Only what discriminates is added to the draft, as the scenario writer's recorded operation, and a minor version is opened only then (question 2). Four proposals per change.
- **Behavior** (`changeBehaviorPacket`, `changeBehavior`): the intent and the new scenarios told in words, checked by `packet/language`, its hash signed by `owner` or `platform-expert:<target>` (question 5). The signature sets `lock` on the new scenarios of the draft; `lockedProblems` now refuses a draft scenario whose lock no longer matches, or a signed one removed. A revise that changes one fails G2 layer 1 with `scenario/locked`.
- **Revise** (`changeRevise`): `ir revise` under the change's run ID; four per change.
- **Limits** (plan 2.4 step 7): three rounds (`limits.changeRounds`), eight questions in all, the reader's, the divergences' and the reviser's on the IR since the change opened (`limits.changeQuestions`), three reads. Past one, an exception packet in words, decided by an owner, signed: freeze as it is (open divergences become code bugs), close with no patch, or park.
- **Behavior-neutral** (question 7): the change closes `neutral`, with no IR operation, when the frozen vectors and walks hold on the edited code and the person said `--neutral` or nothing new discriminated.
- **Caps** (question 9): `budgets.change` is read from the change's run log before each model step; past the soft cap a person is asked, past the hard cap nothing more is spent.

**Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160):** study questions 1, 2, 5, 7, 8, 9 and 10, each as recommended.

**What was checked** (`test/backport.test.ts`): a copy refused and a quotation passing; a non-discriminating scenario left out, and no draft opened when nothing discriminates; a revise that retitles a signed scenario failing layer 1 with `scenario/locked`; ten questions and one round past its limit each ending at an exception packet, closed by an owner; a refactor closing `neutral` with the IR file unchanged.
