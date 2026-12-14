# M8 (code): study before code

2026-12-13 · stream A of `docs/parallel.md` · plan `docs/review/3-piano-rivisto.md` §2.4 (the loop), §4.2 (E1's design), §4.3 (the three checks), §6.1–6.2 (the role and its cost), §M8 · follows M7 (`docs/m7/report-m7.md`, 0055–0059) and reads M9, M12, M14 and M16 as they are on `integration` (0070–0077, 0090, 0100–0107, 0140). Decisions of this stream: 0060–0069.

What this stream builds: the diff reader with its isolated context; the G0 case `notes-diff-questions`; the loop of 2.4, with divergences turned into questions; the three checks on the draft (4.3); `scripts/e1.sh` and the table per change. Not here: E1 itself (real models, the expert's ten changes with their expectations held aside, the two arms, the timed porting): the integrator runs it (§5). Stream G writes the changes, blind; nothing of it is read here.

[V] verified in the code; [P] proposed.

## 1. Where each part touches the code

### 1.1 The change, until M13

- [V] There is no Change object (M13). `budgets.change` exists in the config schema and nothing reads it; the decision log has `change` on an entry (`decisions.schema.json`); M12's ladder takes a `backport` probe from the caller (`api.ts` `handClimb`) and answers `unavailable` without one.
- [P] A **backport record** per change, `.sherpa/changes/<CH-n>.yaml`, with the diff under `.sherpa/changes/<CH-n>/diff.patch`: target, the IR it backports into, the reader's questions and the person's answers, the intent, the Behavior signature, the rounds (proposals, revisions, checks, divergence groups), the counters, the status and the outcome. Every command of a change runs with `--run <CH-n>`, so its cost is the run log of that ID (`metricsOf(root, run)`). M13 makes this the Change; the file is where it starts (question 8).
- [P] The IR is the feature that owns the edited files (by the lock's `ir` of each path). A change that touches only a domain, a port or a composition is out of the loop's reach in M8: it ends at an exception packet that says so (question 10).

### 1.2 The diff reader (2.4 step 1)

- [V] The role `diffReader` is in the config schema and `RoleName` since M6a; no prompt, no case, no call. The scenario writer's context already refuses the words "diff reader" (`scenarios.ts:93`), a check of words, not of content.
- [P] `src/core/backport/reader.ts`, `prompts/diff-reader.md`. Its context, by program: the diff, the touched files as they are now, the IR file it backports into (YAML), the semantics page, and the one-line intent when the arm gives one. The **blind arm** of 4.2 (a) gets the IR and the intent only. It answers at most 5 questions, each with 2–4 options, a default among them, the IR elements it is about and the lines of the diff it cites. A program keeps only questions in words (`packet/language` with the IR's identifiers), at most 5; nothing goes back to the model. The questions are stored in the record and count toward the 8.
- [P] **Isolation.** The reader's output enters no other context: `withheldProblems(root, text)` refuses any context of the scenario writer, the reviser or the repair that holds a run of 8 or more words of any stored question, option or default (`backport/context`), as `hand/context` refuses a person's code (0090). The answers to the reader's questions stay in the record: they are interactions, not decisions, and the authors never read them (question 3).

### 1.3 The intent (step 2)

- [P] `backport intent <CH-n> <text>`: the person's words, refused when they share a run of 8 or more consecutive words with the reader's output, outside quotation marks that cite a question it asked (`intent/copied`, quoting the run). Accepted, it becomes a decision of the IR's log (`side: spec`, `change: CH-n`), signed when a key is given, and the origin of the scenarios. A quoted citation is replaced by "[the question]" in what the authors read (question 1). `--neutral` says the person means no change of behavior.

### 1.4 Scenarios, Behavior, the draft (steps 3–5)

- [P] `backport scenarios <CH-n>`: opens a minor version of the frozen feature if it has none, calls `scenario propose` with the intent (counted: 4 per change), then **C1 in the interpreter**: each new scenario is run on the last frozen version; one that passes there is `scenario/not-discriminating` and is taken out of the draft by a recorded operation (question 2). None left and the frozen vectors and walks hold on the code: `behavior-neutral`, no patch (§1.6).
- [P] `backport behavior <CH-n> --key`: a packet in words (the intent, the new scenarios told as the behavior packet tells them), its hash signed (`signAnswer`, roles `owner` or `platform-expert:<target>`, R7). The signature **locks** the new scenarios in the draft (`lock`, a recorded operation). `lockedProblems` gains the draft's own locks: a revise that changes one fails G2 layer 1 with `scenario/locked`. This also closes the P2 finding of E0 (the reviser rewriting the writer's scenarios).
- [V] `ir revise` gives G2 layer 1's errors to the reviser, `scenario/fails` among them, and leaves out `scenario/locked` (`api.ts:165`). [P] `backport revise <CH-n>` calls it (counted: 4 per change); the reviser may patch the feature, never a locked scenario.

### 1.5 The three checks and the differential (step 5, 4.3)

- [V] The scenario tests print one `SHERPA-OBSERVED` line per step (`g4.ts` `observationsOf`); the fake tools of the tests print the vectors' records, with a hook to change what a step observed (`test/support/code-side.ts`). `generate --cold` already works on a copy.
- [P] `src/core/backport/code.ts`: in a copy of the project, the draft is staged as if frozen (its vectors and walks computed by the engine, never stored in the project), the target's template and data units are written again, the model units keep the bytes on disk (the person's edit), and the pack runs format, lint, build and tests for that IR. Each observed step is compared with the draft's record: **C2** the new scenarios, **C3** the existing ones, the **differential** the 30 walks of the draft. A build that fails is "code and intent disagree" at the build.
- [P] **C1 native** (new scenarios on the code at the base commit) is not built: it is a confirmation, not a gate, and needs a second build of the base tree (question 11).

### 1.6 Divergences as questions, and the exit (steps 6–7)

- [P] `src/core/backport/divergence.ts`: a divergence is a step where the code observed something other than the record. Grouped by cause: the screen and state before the step, the action, the first field that differs. One question per group, in words (`Words`), with three answers: `code` (the intent grows: the person extends it and the loop goes back to step 3, a new round), `intent` (the code has a bug: recorded for the expert), `platform` (a hook or a variance, M14). Default: `intent` (question 4).
- [P] **Exit**: no open group, C2 and C3 hold → `ready`; the draft goes to G2 and freeze as any draft. A C2 failure is "code and intent disagree": the draft is not frozen (`freeze` refuses an IR whose change is not `ready`). Over 3 rounds, 8 questions (reader, divergences and the reviser's `needs-intent` on that IR since the change opened) or the caps of calls (3 reads, 4 proposals, 4 revisions) → **exception packet** in words, signed by an owner: freeze as it is (open groups become code bugs), close with no patch, or park.
- [P] **Behavior-neutral**: the frozen vectors and walks hold on the edited code, and either the person said `--neutral` or no new scenario discriminates. The change closes with no IR operation.
- [P] `budgets.change`: the soft cap stops the loop and asks (exit 3); the hard cap ends it `needs-human`. Read from the change's run log.

### 1.7 G0 case `notes-diff-questions`

- [P] Kind `diff`, through `inspect` as 0077's kinds are, so `evalRun` (shared) is not touched: `runCase` applies the case's edits to a generated file of the sample, opens a change with the diff and the one-line intent, and `inspectG2` hands `diff` to `eval/kinds.ts`. Labels by program: `asked` (at least one question kept), `cites:<hunk>` (a question cites a line of the named hunk), `scenario` (a question written as a scenario: given/when/then, CEL or YAML). The case: the editor clears the title when a save fails (undeclared) beside a rename (declared by "Tidy the editor's save code."). `diffReader` measured by `diff` (`CASE_ROLES`), prompts `diff-reader`, `ir-semantics` (`ROLE_PROMPTS`); summary `diffRecall`, tolerance 0.34.

### 1.8 The table per change and `scripts/e1.sh`

- [P] `src/core/backport/table.ts`: per change, from its record, its run log and what the integrator adds (`.sherpa/changes/<CH-n>/measures.yaml`: the expectations held aside, their rendering, the porting estimate, the expert's answer, the human minutes): the three conditions of fidelity, attempts, G2 rounds, dollars, machine minutes, decisions and interactions, the policy's shadow verdict, the class, the cause of a failure by the step that stopped. Then the sequential rule (≤4 / ≥9 of 10; ≥15 / ≤11 of 20), the return criterion and the economic stops of 4.2. `.sherpa/reports/e1.yaml` and `e1.md`.
- [P] `expect transcribe <ir> <file>`: the scenario writer in a new context, only the expectation's text and the patched IR's vocabulary; the scenario is not added to the IR. `expect check`: run on the frozen IR in the interpreter; condition 1, and "bug adopted" when the transcribed wrong behavior passes.
- [P] `scripts/e1.sh prepare <folder>`: a copy of the sample with its four frozen files and its generated code, a git repository at that base, the simulated signer; `scripts/e1.sh <folder> change <CH-n> <patch> [--blind]`; `scripts/e1.sh <folder> table`.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M8 changes |
|---|---|---|
| 0055 scenario writer | The context is refused on the words "diff reader" | Also on any 8-word run of a stored reader output; same check for the reviser |
| 0055 locks | Scenarios are locked at freeze | Also at the Behavior signature of a change, in the draft |
| 0059 §14 exit | 3 reviews or 8 reviser questions per version, then a person | Within a change, the 8 count the reader's and the divergences' too, and the rounds are the loop's |
| 0016 freeze | G2 passed and approved → freeze | Also refused while the IR's open change is not `ready` |
| 0090 hand code | Rung `backport` is the caller's | M8's loop is that probe (taken when the change is `ready` or neutral) |

## 3. Questions whose answers change the work

1. **A quotation of the reader in the intent.** [Recommended] Kept in the signed intent, replaced by "[the question]" in what the scenario writer and the reviser read, so no reader text reaches them. Alternative: refuse any quotation longer than 7 words. Changes: one function.
2. **A new scenario that does not discriminate.** [Recommended] Taken out of the draft by a recorded program operation and listed in the round. Alternative: kept, and the Behavior packet says it adds nothing. Changes: one step.
3. **The answers to the reader's questions.** [Recommended] In the change record only, never in the decision log: the intent is where the person's meaning reaches the authors. Alternative: in the log, code side (`side: code`), which the authors do not read either. Changes: where they are written.
4. **The default of a divergence question.** [Recommended] "The intent holds" (the code has a bug): a default never adopts the code's behavior. Changes: one constant.
5. **Who signs Behavior.** [Recommended] `owner` or `platform-expert:<target>` of the edited target (R7). Changes: a role list.
6. **A reader's question that is not in words.** [Recommended] Dropped and reported; it does not go back to the reader. Alternative: one retry, which costs a call. Changes: one branch.
7. **Behavior-neutral.** [Recommended] As in §1.6: the code holds the frozen vectors and walks, and the person said so or nothing new discriminates. Changes: the rule.
8. **Where the change lives.** [Recommended] `.sherpa/changes/CH-n.yaml`, which M13 extends. Changes: a path.
9. **`budgets.change`.** [Recommended] Enforced by the loop from the change's run log, between steps (a call in progress finishes). Changes: where it is read.
10. **A change outside a feature.** [Recommended] Exception packet in M8. Changes: the scope of E1's ten changes (stream G should know).
11. **C1 native.** [Recommended] Not built in M8 (a confirmation, a second build per change). Alternative: build it, 2–5 machine minutes more per change. Changes: one function.

None is blocking: I go on with every recommendation.

## 4. Stops

- The staging of a draft in a copy cannot write the test units without changing a pack: then C2/C3 run only in the interpreter and the report says so.
- The sample's recording test fails because of a new role in the config: the recording is regenerated with no model call and the report says so.

## 5. What the integrator's measurement run needs

- A G0 baseline accepted on a copy with `diffReader` (Sonnet 5.5, medium) in the config and the new case: about $0.1 for the case, plus the suite as M9/M16 already plan it.
- E1 as 4.2 says, with `scripts/e1.sh`: 10 changes, the two arms on the five with a one-line intent, three repetitions of the part without a person, the negative controls. Plan's estimate $40–63; M7's measures put a one-round change at $0.75–1.00, so $25–45 is more likely. Native builds per change: 15–30 machine minutes.

## 6. Order of work

1. Tests first for M8's negative tests: the reader's output not in the scenario writer's context; an intent copying the reader refused, a quotation passes; 20 divergences of one cause give one question; a scenario that passes on the last frozen IR is `scenario/not-discriminating`; a revise that changes a locked scenario fails layer 1; an intent that contradicts the code produces no patch; past 3 rounds or 8 questions, an exception packet.
2. The record, the reader, the intent; isolation.
3. Scenarios, C1, Behavior and its locks; revise.
4. The code run, divergences, the exit; freeze's guard.
5. The G0 case; the table; `scripts/e1.sh`; decisions 0060–0064; the full suite.
