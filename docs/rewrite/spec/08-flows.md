# 08 Flows (`FLOW`)

## Purpose

A flow is the only way the specification of an app changes and the only way its code is regenerated from a new specification: a person starts it, answers what it asks, gives one green light per attempt, and from then on only programs run. This file defines the flow record, how a client drives a flow (`flow.status`, `flow.next` and the acts), the phases of every flow kind (creation, new feature, intent, rename, changed asset, code flow), the green light and the apply after it, the failures that return a flow to iteration, park, resume, close, rebase, cancel, worktrees, crash resumption, code people keep, and the inbox. The interview, the IR writer, the gates and the models a flow calls are specified in their own files and only placed here.

## Concepts

- **Project, person, engine, model, tool, act:** [README.md](README.md) §Words. **Record, committed record, machine file, record ID, value hash, writer lock, apply:** [01-records.md](01-records.md).
- **Brief, link, phase of the interview, ready, topic map, meter, proposals, amendment:** [05-interview-brief.md](05-interview-brief.md). **IR writer, clarification, harmonise, reviser, scenario writer, recorded operation:** [06-ir-writing.md](06-ir-writing.md). **Gate, layer, judge, finding, packet, packet language, evaluator, verdict record:** [07-gates.md](07-gates.md). **Unit, unit key, code hash, person unit, escalation, staging copy of a generation:** [09-generation.md](09-generation.md). **Role, label, call cache, run log, cancellation:** [11-models.md](11-models.md). **Target, setting, signing mode, act record:** [13-targets-release.md](13-targets-release.md).
- **Flow:** one run of the specification→code workflow (a spec flow) or of the code→specification→code workflow (a code flow), kept in one **flow record** `.sherpa/changes/CH-<uuid>.yaml` ([01-records.md](01-records.md)). Its ID is the record ID with prefix `CH`; its title is the request, intent or edit in a person's words.
- **Kind and entry:** what a flow was started for (FS-FLOW-02). The kind is `create`, `spec` or `code`; the entry says how it entered.
- **Held IR files:** the IR files a flow makes or changes (`irs`), in the order they will freeze. While a flow is open or parked, no other flow may change them (FS-FLOW-05).
- **Base:** what was frozen, and the commit, when the flow started (FS-FLOW-06). A flow is **behind** when its base moved (FS-FLOW-56).
- **Phase and step:** where a flow is. The phase is one of `interview`, `diff`, `backport`, `ir`, `g2`, `green-light`, `apply`, `done`, `closed` (FS-FLOW-10); the step names the machine step or the wait inside it. Both are computed by `flow.status` from the record and the project; neither is stored.
- **Machine step:** one unit of machine work that `flow.next` runs (FS-FLOW-09). **Wait:** what a person must do before the flow can go on: an act, the answers to questions, or the removal of a cause (`unblock`).
- **Act:** something only a person does, bound to the hash of what they were shown ([FS-PRIN-09](00-principles.md)); recorded as an act record ([13-targets-release.md](13-targets-release.md)).
- **Question:** a thing the engine needs a person to decide, with a proposed answer, open until a person answers ([FS-PRIN-07](00-principles.md)). Its **source** (`by`) says who asks (FS-FLOW-12).
- **Attempt:** the part of a flow that ends in one green light. The first attempt starts with the flow; a new one starts when a failure after a green light returns the flow to iteration (FS-FLOW-34).
- **Green light:** the one approval a person gives per attempt, on the green-light packet, kept as one approval record `GL-<uuid>` (FS-FLOW-31).
- **Staging copy:** the copy of the project in which an attempt's freezes, generation, G3 and G4 are computed before anything reaches the project (`.sherpa/cache/staging/<flow>/`, FS-FLOW-28).
- **Route:** for a code flow, which way the person's edit takes back into the specification: `token`, `neutral` or `backport` (FS-FLOW-40). **Round:** one intent of a backport and what follows from it (FS-FLOW-42). **Divergence group:** the scenarios that first differ between the person's code and the draft at the same place for the same cause (FS-FLOW-45).
- **Fate:** what becomes of each file of a person's edit at the green light (FS-FLOW-47).
- **Exception packet:** the packet a code flow shows when it cannot go on by itself, with the choices `continue`, `park` and `close` (FS-FLOW-48).
- **Stub:** the record the main tree keeps of a flow that lives in a git worktree (FS-FLOW-61).
- **Inbox:** the read that lists every open question of the project, from every flow and source (FS-FLOW-68).

## Rules

### The flow record

#### FS-FLOW-01 A flow is started only by `flow.start`, and is one record

A flow begins only with `flow.start`, a write that names its kind and entry with their parameters. The engine draws the flow's ID once (FS-REC-11), writes the flow record and nothing else that the start does not need (a diff file, a worktree, an opened version), and returns the ID and the flow's first status. Nothing else creates a flow: no read, no generation, no gate, no other act. Every later step and act of the flow names it by its ID; a well-formed ID that names no flow of the project is refused (`flow/unknown`, exit 2).

- **Source:** decisions 0170 (two flows, the record underneath), 0171 (the `flow.*` facade); old docs `docs/sherpa.md` §6, §6.8; observed behaviour (ts-oracle-2 `src/core/change/change.ts`: a start writes the record and the diff and nothing else).
- **Acceptance:**
  - `fs_flow_01_start_writes_one_record`: *Given* an empty Lend project with its configuration, *when* `flow.start` opens a creation flow with Lend's request, *then* exactly one file appears under `.sherpa/changes/`, its ID has the form `CH-<uuid>`, and its title is the request.
  - `fs_flow_01_unknown_flow_is_usage`: *Given* the same project, *when* `flow.status` is called with a well-formed `CH-…` that no record has, *then* it exits 2 with `flow/unknown`.

#### FS-FLOW-02 Kinds and entries

A flow has exactly one kind and one entry:

| Kind | Entry | Started with | What it changes |
|---|---|---|---|
| `create` | `interview` | a brief name and the person's request | a new app: a new brief, every IR file, every target |
| `spec` | `feature` | an existing brief and a request | a new feature of an existing app: new links, new files, new minor versions of files it edits |
| `spec` | `intent` | a frozen feature and the person's intent | a new minor version of that feature |
| `spec` | `refactor` | a frozen IR file, an element, a new name and the derived names ticked | new versions of every file naming the element (FS-FLOW-20) |
| `spec` | `asset` | the path of an asset a person changed | a patch version of every file binding it (FS-FLOW-21) |
| `code` | `diff` | a target and a diff of its generated code | the IR through the backport, or the code of one target only |
| `code` | `unit` | a target and the path of a person unit that generation escalated | the person unit, as FS-FLOW-51 says |

A start with parameters of another entry, or with none, is refused (`flow/entry`, exit 2). There is no entry from drafts: no draft exists outside a flow (FS-FLOW-05).

- **Source:** decisions 0170, 0172, 0181; plan §3.11 (flow B inserts `diff` and `backport`); owner (answer "Engine-only": `ir.edit` and `ir.rename` are never person acts); new: the entries `asset` and `unit`.
- **Acceptance:**
  - `fs_flow_02_each_entry_starts`: *Given* Lend after E01, *when* one flow of each entry is started on a copy of it with valid parameters, *then* each opens with the kind and entry of the table.
  - `fs_flow_02_mixed_parameters_are_refused`: *Given* Lend after E01, *when* `flow.start` names both an intent and a diff, *then* it exits 2 with `flow/entry` and no record is written.

#### FS-FLOW-03 What a flow record holds

The flow record holds, and only the engine writes: its ID, title, kind and entry, the time it opened and its state (`open`, `parked`, `elsewhere`, `done`, `closed`); the parameters it started with; its base (FS-FLOW-06); its held IR files with, for each, the version it came from and the version it makes; for a creation or new feature, the brief, the links the flow opened, and `confirmed.brief` with the hash, packet, turn and carried confirmations ([05-interview-brief.md](05-interview-brief.md)); for a code flow, the target, the diff's files, the hashes of the held files (FS-FLOW-39), the route and the rungs tried, the rounds, the intent and the fates; the flow's own questions with their answers (FS-FLOW-12); the confirmations given; every packet it staged, by hash; the attempts, each with its green light, its outcome and what it froze; the running step and the steps done (FS-FLOW-64); the worktree and branch, if any; and an outcome in words. It never holds a prompt, a model's answer text beyond what a person was shown, a secret, or a value of a machine. Its packets are kept, text and object, under `.sherpa/changes/CH-<uuid>/packets/`.

- **Source:** old docs `docs/sherpa.md` §6.8 (the fields of the session record); decision 0170 (fields added for the two flows); plan §3.10; principles FS-PRIN-03, FS-PRIN-16.
- **Acceptance:**
  - `fs_flow_03_record_is_canonical_and_complete`: *Given* E06 at its green light, *when* the flow record is read, *then* it holds the target, the diff's files with their hashes, the rungs tried, the route `backport`, the intent, the cross-platform question with its answer, and the staged packet's hash, and its bytes are the canonical form of its data.
  - `fs_flow_03_record_holds_no_machine_value`: *Given* the records of E01 to E09, *when* they are searched for the settings folder's path, the simulator name and the secret's value of the test setup, *then* none is found.

#### FS-FLOW-04 A start checks everything first and opens nothing when refused

Every check a start can make before the flow opens is made first, and a refused start writes nothing: an IR file that does not exist or is not frozen when the entry needs it frozen (`flow/not-frozen`, exit 5), a held file another flow holds (FS-FLOW-05), a refactor the rename's trial refuses (FS-FLOW-20), a diff whose paths are outside the target's root or name no generated file (`diff/paths`, exit 5), a worktree from uncommitted work (FS-FLOW-61), a target the project does not have (`flow/target`, exit 2), a brief that does not exist for `feature` or that exists for `create` (`flow/brief`, exit 5). The refusal names the rule and its subject.

- **Source:** decision 0181 ("a refusal comes before any flow opens: `flow.start` tries the same refactor first"); observed behaviour (ts-oracle-2 `src/core/change/change.ts`: worktree and diff checks before the record is written); new: one rule for every refusal at start.
- **Acceptance:**
  - `fs_flow_04_refused_rename_opens_nothing`: *Given* Lend after E01, *when* a rename of `Loan` to `Friend` in `lend.domain` is started, *then* it exits 5 with `ir/rename/collision`, and the tree is byte-identical to before.
  - `fs_flow_04_diff_outside_target_is_refused`: *Given* Lend after E01, *when* a code flow on `ios` is started with a diff whose file is under `native/ios/`, *then* it exits 5 with `diff/paths` and no record is written.

#### FS-FLOW-05 Every draft belongs to exactly one flow

Every IR file that is a draft is held by exactly one flow that is `open`, `parked` or `elsewhere`. A flow holds its files from the step that opens their versions until its apply is done or the flow is closed. A start, or a step, that would open or change a file another flow holds is refused (`flow/held`, exit 5), naming the holder by ID and title. A draft that no flow holds is reported by `check` (`flow/orphan-draft`, an error) and no flow may freeze it; it can only be removed by closing (FS-FLOW-55) or by the flow that made it.

- **Source:** S1-09 (a flow holds its IR until its green light is applied or it closes); decision 0181 (`rename/draft`); principle FS-PRIN-02 and Q-PRIN-2 (a version opens only inside a flow); old docs `docs/sherpa.md` §6.7.
- **Acceptance:**
  - `fs_flow_05_second_flow_on_held_file_is_refused`: *Given* an open intent flow on `lend.loans`, *when* a rename touching `lend.loans` is started, *then* it exits 5 with `flow/held` naming the first flow's ID and title.
  - `fs_flow_05_orphan_draft_is_reported`: *Given* a draft of `lend.friends` whose flow record was deleted outside the engine, *when* `check` runs, *then* it reports `flow/orphan-draft` on `lend.friends`.

#### FS-FLOW-06 The base of a flow

At its start a flow records its base: the version and content hash of every frozen IR file of the project, and, in a git repository, the commit of `HEAD` and, when the flow has a branch, the branch's commit. A creation flow's base is what is frozen when it starts (nothing, for a new app); the versions a flow freezes itself are its own work, never a move of its base.

- **Source:** decision 0170 ("`behind` unchanged", a creation's base); old docs `docs/sherpa.md` §6.7; observed behaviour (ts-oracle-2 `src/core/change/base.ts`: `frozen: {id@version: hash}`, branch and commit).
- **Acceptance:**
  - `fs_flow_06_base_lists_frozen_files`: *Given* Lend after E01, *when* an intent flow starts on `lend.loans`, *then* its base lists the eight frozen files with their versions and content hashes and the commit of `HEAD`.
  - `fs_flow_06_own_freezes_are_not_a_move`: *Given* E01 after its apply, *when* the flow's status is read, *then* the flow is not behind.

### Driving a flow

#### FS-FLOW-07 `flow.status` is a pure read

`flow.status {id}` is a read ([FS-PRIN-13](00-principles.md)) and a pure function of the flow record, the project's files and the clock. It returns: the kind, entry and state; the phase and step; `next`, the machine step `flow.next` would run, or none; `waiting`, what a person must do, or none (FS-FLOW-08); the attempt number; `behind` with its reason when the base moved (FS-FLOW-56); for interview phases, the meter and the topic map ([05-interview-brief.md](05-interview-brief.md), [FS-MODEL-38](11-models.md)); and the cost of the flow so far (FS-FLOW-70). It exits 0 when a machine step is next or the flow is `done` or `closed`, and 3 when a person must act. A fact only a write can record (a step left running by a dead process, a pending apply, a base that moved) is reported, never recorded, by `flow.status`.

- **Source:** plan §3.11 (`status` is a pure function); S1-03 (a read reports, the next write records); decision 0171; old docs `docs/sherpa.md` §6.2.
- **Acceptance:**
  - `fs_flow_07_status_writes_nothing`: *Given* each flow of E01 to E09 stopped at each of its waits and machine steps, *when* `flow.status` runs, *then* the tree is byte-identical before and after (property over the stops).
  - `fs_flow_07_status_exits_3_on_a_wait`: *Given* E01 at its functional review packet, *when* `flow.status` runs, *then* it exits 3 and `waiting` names `flow.ready` and the packet's hash.

#### FS-FLOW-08 Exactly one party acts next

At every point of an open flow exactly one of these holds: a machine step is next and nothing waits for a person; or a person must act, and `waiting` says what: the act's method, the subject, the packet hash for an act bound to one, the open questions (FS-FLOW-12), and `why` in words when nothing else says it. `flow.status` never offers a machine step while a person must act, and never waits for a person while a machine step could run. A parked flow waits for `flow.resume`; a behind flow waits for `flow.rebase`; a stub waits for the worktree (FS-FLOW-61).

- **Source:** plan §4.2 ("status never offers a step while a person must act"); decision 0171; old docs `docs/sherpa.md` §6.2 (the `waiting` shape).
- **Acceptance:**
  - `fs_flow_08_never_both`: *Given* any interleaving of acts and steps over E01, E06 and E07 (property, generated sequences), *when* `flow.status` is read after each, *then* `next` and `waiting` are never both set and never both empty on an open flow.

#### FS-FLOW-09 `flow.next` runs exactly one machine step

`flow.next {id}` is a write that runs the one machine step `flow.status` names as `next`, and returns what ran and the new status. When a person must act, it runs nothing and exits 3 with the same `waiting`. A step that ends in a wait (a question, a packet) exits 3; a step that completes with another machine step next exits 0. The client never names a step: the engine decides the order. The machine steps are:

| Phase | Steps |
|---|---|
| `interview` | ask the next question; write the brief and run G1 for a review; propose architecture ([05-interview-brief.md](05-interview-brief.md)) |
| `diff` | read the diff (FS-FLOW-42); try the token rung (FS-FLOW-41); propose across platforms (FS-FLOW-46) |
| `backport` | write scenarios (FS-FLOW-43); revise; check the person's code (FS-FLOW-44) |
| `ir` | open versions (FS-FLOW-14); clarify, merge, harmonise, write, write scenarios, revise ([06-ir-writing.md](06-ir-writing.md)); rename (FS-FLOW-20); record an asset (FS-FLOW-21) |
| `g2` | Verify, with the judges and the mutation search (FS-FLOW-22, FS-FLOW-24) |
| `green-light` | stage the packet and run the evaluator (FS-FLOW-28) |
| `apply` | run the attempt's programs again and apply (FS-FLOW-32) |

- **Source:** plan §3.11 (`next` runs exactly one machine step); decision 0171; old docs `docs/sherpa.md` §6.2.
- **Acceptance:**
  - `fs_flow_09_next_runs_one_step`: *Given* E01 after architectural ready, *when* `flow.next` runs once, *then* the record's steps grow by exactly one, the pre-flight clarification, and the run log holds the calls of that step only.
  - `fs_flow_09_next_on_a_wait_runs_nothing`: *Given* E01 waiting for an interview answer, *when* `flow.next` runs, *then* it exits 3, the tree is unchanged and no call is made.

#### FS-FLOW-10 The phases, in order

Each kind passes through its phases in this order, and never back except where a rule of this file sends it back:

- `create`: `interview` (functional, then architecture by interview or proposals) → `ir` (clarify ⇄ harmonise, write) → `g2` → `green-light` → `apply` → `done`.
- `spec` `feature`: as `create`, on new links of the existing brief (FS-FLOW-17).
- `spec` `intent`, `refactor`, `asset`: `ir` → `g2` → `green-light` → `apply` → `done`.
- `code`: `diff` → (`backport` → `ir` when the route is a backport) → `g2` → `green-light` → `apply` → `done`.

A failure after a green light returns the flow to `ir` or holds it in `green-light` (FS-FLOW-34); a judge's or evaluator's "change" returns it to `ir` (FS-FLOW-23, FS-FLOW-27); an amendment before writing returns it to `interview` ([05-interview-brief.md](05-interview-brief.md)). `closed` is reached only by FS-FLOW-55, `done` only by FS-FLOW-32.

- **Source:** plan §3.11 (the spine); decision 0170 (the phase spine); CR-1 §2 (the workflow); old docs `docs/sherpa.md` §6.1.
- **Acceptance:**
  - `fs_flow_10_phase_trace_per_kind`: *Given* E01, E03, E04, E05 and E06 run to `done`, *when* the sequence of phases each passed is listed from the record's steps, *then* each equals its kind's sequence above.

#### FS-FLOW-11 Acts are typed, allowed only in their wait, and bound to what was shown

Every act names the flow and, when it is bound to a packet, the packet's hash. The engine accepts an act only when the flow's `waiting` names that act (or, for `flow.decide` with `park` or `close`, while any wait for a person is open, FS-FLOW-53, FS-FLOW-55); otherwise it is refused (`flow/not-waiting`, exit 5) and nothing is written. An act bound to a packet is checked as [FS-PRIN-09](00-principles.md) says: the engine recomputes the packet and refuses a changed one (`packet/stale`, exit 5) and one the flow never staged (`packet/unseen`, exit 5). The act is recorded as an act record of the person who gave it (who, when, the packet's hash, and a signature when the project signs, [13-targets-release.md](13-targets-release.md)). An act a person may give in words (an answer, an intent, an amendment) takes free text; no act takes the content of an IR element ([FS-PRIN-02](00-principles.md)).

- **Source:** principle FS-PRIN-09; decisions 0179, 0183, 0186; S1-07, S1-12; CR-1 §4 (acts at a glance); old docs `docs/sherpa.md` §1.3.
- **Acceptance:**
  - `fs_flow_11_act_outside_its_wait_is_refused`: *Given* E01 waiting for an interview answer, *when* `flow.greenLight` is given with any hash, *then* it exits 5 with `flow/not-waiting` and nothing is written.
  - `fs_flow_11_act_records_its_person`: *Given* E04 at its scenario confirmation under the test's git identity, *when* the confirmation is given, *then* the flow record's confirmation names that identity, the time and the packet's hash.

#### FS-FLOW-12 Every question of a flow is in one list

Whatever source asks, a question a person must answer for a flow to go on appears in the flow's `waiting.questions`, with: its ID; its source (`by`); its subject (a brief, an IR file, a unit, the flow); the question in words that pass the packet language ([07-gates.md](07-gates.md)); its options in the order the source gives, each with its consequence when the source gives one; the proposed answer, marked; and the IDs it is about. The sources are: `interviewer`, `irWriter` (clarification), `harmonise`, `brief` (an open question of the flow's brief), `reviser`, `judge` (G2 findings, answered with `finding.decide`, [07-gates.md](07-gates.md)), `evaluator`, `reader`, `divergence`, `crossPlatform`, `failure`, `personCode`, `cap`, `version` and `edit`. When several are open, the order is: the brief's, the clarification's and harmonise's, the reviser's, the judges', then the flow's own, each in the order they were asked. The flow's own questions (`reader` to `edit`) are kept in the flow record with IDs `Q-<uuid>`; the others are kept where their own file says.

- **Source:** plan §3.5 (`QuestionSource`: every doubt to a person is one mechanism); decisions 0160, 0184, 0186 (the order at the packet: brief, reviser, judges); old docs `docs/sherpa.md` §6.2 (`questions` is the one place).
- **Acceptance:**
  - `fs_flow_12_questions_are_ordered_by_source`: *Given* a flow with one open question of its brief, one reviser question and one judge question, *when* `flow.status` is read, *then* `waiting.questions` lists them in that order, each with its source, proposed answer and `about` IDs.
  - `fs_flow_12_question_text_passes_language`: *Given* every question the flows of E01 to E09 ask, *when* the packet language check runs on their words, *then* none names a framework or a platform API.

#### FS-FLOW-13 Answering a question

A question is answered by the act its wait names (`flow.answer {id, question, answer}` for every source except `judge`); an answer to a question asked in a link (`interviewer`, `irWriter`, `harmonise`) is a turn of that link and follows [05-interview-brief.md](05-interview-brief.md), refusals included; an answer to a `reviser` question is written by the engine as a decision-log entry with `closes` naming it, as [06-ir-writing.md](06-ir-writing.md) says, and the reviser runs again. The answer is an option, by its number or text, or the person's own words; a proposed answer counts only when a person gives it ([FS-PRIN-07](00-principles.md)). An answer is a recorded answer, never an approval ([FS-PRIN-08](00-principles.md)); it holds while its subject has the hash it had when it was asked, and a question whose subject changed is asked again. A question is never answered by time, by a model, by a policy or by a count; an answer outside the options is taken in the person's words, and when its source must act on it (a reviser, a merge), the source reads those words as data. Answering the last open question of a wait does not run the next machine step.

- **Source:** principle FS-PRIN-07; decisions 0160, 0161, 0184; old docs `docs/sherpa.md` §6.2 (options, the default, free answer).
- **Acceptance:**
  - `fs_flow_13_free_answer_is_kept`: *Given* E06 at the reader's first question, *when* the person answers in words not among the options, *then* the answer is kept as written, the question is closed and the next wait follows.
  - `fs_flow_13_answer_is_voided_by_a_change`: *Given* a reviser question answered on a draft, *when* the draft changes the element the question is about, *then* the question is open again.

#### FS-FLOW-14 Versions open only as steps of a flow, at a level a program or a person chose

A new version of a frozen IR file is opened only by a step of the flow that will hold it ([FS-IR-73](02-ir.md)), at this level: **minor** for an intent, a new feature's edit of an existing file, a backport, and a cross-platform proposal accepted; **patch** for a changed asset; the level FS-FLOW-20 computes for a rename; and, for a dependent outside the flow's files that the new versions take out of its range, the same level as its provider's change (FS-FLOW-28). When a draft's level check ([FS-IR-70](02-ir.md)) fails because the change needs a higher level, the flow asks the person (`by: version`): "this change removes or changes what <file> provided; open a major version?", with `yes` and `no` and no proposed answer. `yes` reopens the file at the higher level and the draft's operations are replayed on it; `no` returns the draft to the reviser with the person's words. A major version is never opened without that answer.

- **Source:** decisions 0172 ("a major is always the person's"), 0181 (levels of a rename), 0160/0111 (dependents bumped at the same level); principle FS-PRIN-02, Q-PRIN-2.
- **Acceptance:**
  - `fs_flow_14_intent_opens_a_minor`: *Given* Lend after E01, *when* E04's intent flow opens `lend.loans`, *then* the draft is 0.2.0 and its chain starts at the frozen copy's data hash.
  - `fs_flow_14_major_needs_the_person`: *Given* an intent flow whose revised draft removes a provided error, *when* Verify reports `ir/version/minor`, *then* the flow waits on a `version` question with no proposed answer, and opens no major version until `yes` is answered.

### The specification phases

#### FS-FLOW-15 The interview phases of a creation flow

A creation flow starts in `interview` on its functional link. Its machine steps and acts are those of [05-interview-brief.md](05-interview-brief.md): one question per `flow.next`, answered with `flow.answer`; `flow.review` and the review packet; `flow.ready functional` with its required `then` (`interview` or `propose`); the architecture by an interview on its own link or by proposals and `flow.accept`, with every high-risk proposal named; `flow.amend`; and `flow.ready architecture`, which is the brief's confirmation. The flow places them and adds only this: no count of questions, turns, phases or reviews ends or pauses the phase ([FS-PRIN-12](00-principles.md)); the phase ends only by a person's ready; the meter and topic map are in `flow.status` for each phase; and the flow leaves `interview` for `ir` only after architectural ready.

- **Source:** CR-1 §2, §3 (CR-1.1 to CR-1.6), §4; OQ-2 (architectural ready is the confirmation), OQ-3; plan §3.11.
- **Acceptance:**
  - `fs_flow_15_ready_architecture_moves_to_ir`: *Given* E01 at the architecture packet after `flow.accept`, *when* `flow.ready architecture` is given on its hash, *then* the brief's confirmation is recorded with the brief's hash and `flow.status` shows phase `ir` with the pre-flight clarification next.
  - `fs_flow_15_long_interview_never_stops`: *Given* a scripted developer who answers 200 questions without giving ready, *when* `flow.next` runs after each answer, *then* each run asks one more question, none exits other than 3, and the phase is still `interview`.

#### FS-FLOW-16 The IR phase: clarification, harmonise, writing

After architectural ready the flow runs, as machine steps, the IR writer's pre-flight clarification, the merge of answers, harmonise, and the writing of each kind in order, as [06-ir-writing.md](06-ir-writing.md) says; their questions (`irWriter`, `harmonise`) wait in the flow, and a kind that asks instead of writing returns the flow to clarification. The flow adds: harmonise runs after every merge and the flow does not write a kind while a harmonise pass has an open question; an amendment is refused once the IR writer's first call, the pre-flight clarification included, was made (`amend/after-write`, exit 5, [05-interview-brief.md](05-interview-brief.md)); the scenario writer runs on each new feature after its file is written; and the brief's confirmation counts for the brief's current hash only along links harmonise passed clean ([05-interview-brief.md](05-interview-brief.md)). There is no bound on clarification or harmonise passes; each pass waits for a person.

- **Source:** CR-1 §6 (where clarification sits, the harmonisation gate, "ready still holds"), §3 (CR-1.6 amendments refused after `write`); plan §3.11.
- **Acceptance:**
  - `fs_flow_16_harmonise_question_blocks_writing`: *Given* E01 after the clarify merge with harmonise's finding about the new due-date entry open, *when* `flow.next` runs, *then* it exits 3 with that question and no kind is written.
  - `fs_flow_16_amend_after_write_is_refused`: *Given* E02 after the pre-flight clarification's call was made, *when* `flow.amend` is given, *then* it exits 5 with `amend/after-write`.

#### FS-FLOW-17 A new feature: both phases on new links, beside frozen files

A `spec` flow with entry `feature` runs both interview phases on new links of the app's brief ([05-interview-brief.md](05-interview-brief.md)); a functional ready with `then: unchanged` records that the feature changes no architecture and skips the architecture phase. The IR writer proposes new files and edits beside the frozen ones: a new file over an existing one is refused, each frozen file it edits is opened at the next minor version (FS-FLOW-14), and the flow's held files are the new files and the new versions in the order they will freeze. If the writer later needs an architecture the brief does not have, it asks (`irWriter`), even after `then: unchanged`. Only one flow at a time may append links to one brief's chain (`brief/busy`, exit 5, [05-interview-brief.md](05-interview-brief.md)).

- **Source:** decision 0172 (the incremental interview, limits); CR-1 §3 (CR-1.9 incremental flows, `--then unchanged`); plan §4.4 (E03).
- **Acceptance:**
  - `fs_flow_17_writer_edits_open_minors`: *Given* E03 after its ready with `then: unchanged`, *when* the writer proposes a new feature file and an edit of `lend.app`, *then* the new file is a draft 0.1.0, `lend.app` is opened at its next minor version, and no frozen copy changes.
  - `fs_flow_17_second_flow_on_the_brief_is_refused`: *Given* E03 open in its functional phase, *when* another new-feature flow on Lend's brief is started, *then* it exits 5 with `brief/busy` naming E03's flow.

#### FS-FLOW-18 A typed intent on a frozen feature

A `spec` flow with entry `intent` names a frozen feature and the person's intent in their own words. Its start records the intent as a recorded answer of the person, kept in the flow record and in the feature's decision log ([06-ir-writing.md](06-ir-writing.md)), and opens the next minor version of the feature (FS-FLOW-14). Its `ir` phase then runs: the scenario writer, from the intent and the feature's vocabulary; the scenario confirmation (FS-FLOW-19); the reviser, which makes the draft hold the confirmed scenarios. Then Verify (FS-FLOW-22). A new intent on the same feature while the flow is open is a new round of the same flow, given with `flow.intent`, and needs a new confirmation of the scenarios it adds.

- **Source:** old docs `docs/sherpa.md` §6.3 (intent on a frozen feature: intent, scenarios, confirmation, revise); decision 0183 (the intent and the confirmation are answers).
- **Acceptance:**
  - `fs_flow_18_intent_to_confirmation`: *Given* Lend after E01, *when* E04's intent flow starts and `flow.next` runs once, *then* the intent is in the flow record and the decision log, `lend.loans` 0.2.0 is a draft, and the flow waits for `flow.confirm` on the scenarios' packet.

#### FS-FLOW-19 Confirming scenarios is a recorded answer

When the scenario writer added scenarios to a draft in a flow (an intent, a backport round, a new feature), the flow stages a scenarios packet (the intent, and each new scenario in words, [07-gates.md](07-gates.md)) and waits for `flow.confirm {id, packet}`. The confirmation is a recorded answer bound to the packet's hash, kept in the flow record; it is never an approval record. A scenario confirmed in the flow, or unchanged since the last frozen version, counts as shown to a person for every reader that asks so ([07-gates.md](07-gates.md)). A correction is an answer in words (`flow.answer` on the packet's question), after which the scenario writer runs again. Confirmed scenarios become locked when the version is frozen ([FS-IR-52](02-ir.md)).

- **Source:** decision 0183 (the scenarios' confirmation replaces Behavior's signature), 0188 (P2 reads what was shown); old docs `docs/sherpa.md` §6.4 step 5.
- **Acceptance:**
  - `fs_flow_19_confirmation_is_not_an_approval`: *Given* E04 at its scenarios packet, *when* the confirmation is given, *then* the flow record holds it with the packet's hash and `.sherpa/approvals/` is unchanged.
  - `fs_flow_19_confirmation_on_stale_packet_is_refused`: *Given* the same packet, *when* the draft changes and the confirmation is given with the old hash, *then* it exits 5 with `packet/stale`.

#### FS-FLOW-20 A rename is a spec flow with no model call

`flow.preview {ir, rename: {element, to}}` is a read: in a copy, it lists the versions the rename would open, every value it changes, the prose that names the element (told, not changed) and the **derived names**: other top-level IDs of the file that hold the element's name as a whole part (`LoanLifecycle` in `LoanLifecycleModel` or `loanLifecycleShown`, not in `LoanLifecycles`), with the part renamed and its case kept. A `spec` flow with entry `refactor` takes the element, the new name and the derived names the person ticked; a name the preview did not offer is refused (`rename/not-derived`, exit 5). Its one `ir` step renames with no model call ([FS-IR-69](02-ir.md)): it opens a new version of the file and of every frozen file naming a renamed element, at **major** when a renamed element is, or is named by, what the file provides, otherwise **minor**, all major when the trial still finds a minor that no longer keeps what it provided; moves the requirements to the new versions; and records the renames as operations `by: rename`. It is applied to the project by one journaled apply ([FS-REC-17](01-records.md)). A locked scenario that differs only by the rename stays locked ([FS-IR-52](02-ir.md)), and the green-light packet shows the change. Then Verify, the packet, the green light and the apply, as for any spec flow.

- **Source:** decision 0181 (the refactor flow, levels, derived names, preview, refusals); owner answer "Engine-only" (`ir.edit`, `ir.rename` are engine-internal); S1-18.
- **Acceptance:**
  - `fs_flow_20_rename_makes_no_call`: *Given* Lend after E01 and a provider that refuses every call, *when* E05 renames `LoanLifecycle` to `LoanLife` in `lend.domain` and runs to `done`, *then* no call is made, `lend.domain` and `lend.loans` have new versions, and every reference changed by operations `by: rename`.
  - `fs_flow_20_preview_writes_nothing`: *Given* the same project, *when* `flow.preview` is read for the rename, *then* the tree is unchanged and the result lists both versions, their levels and the derived names.

#### FS-FLOW-21 A changed asset is a patch version

An asset file is the person's ([FS-IR-80](02-ir.md)), except a strings catalogue, which the engine writes and changes only through a writing step of a flow ([06-ir-writing.md](06-ir-writing.md) FS-WRITE-19); when an asset's bytes no longer match the hash an IR file binds, `check` reports `ir/asset/hash` and the file cannot be frozen again until a flow records the new hash. A `spec` flow with entry `asset` names the asset's path; its one `ir` step opens a **patch** version of every frozen file binding it and records the new hash by an operation `by: asset`. Verify then requires a patch's vectors to be unchanged ([FS-IR-70](02-ir.md)); an asset change that changes behaviour fails as `ir/version/patch` and the flow asks the `version` question (FS-FLOW-14). The green light regenerates every target from the new asset.

- **Source:** decision 0010 (assets bound by hash); [FS-IR-80](02-ir.md) ("a changed asset needs a new version of the file that binds it"); new: the entry; the strings catalogue is the engine's (Q-WRITE-2 of [06-ir-writing.md](06-ir-writing.md)).
- **Acceptance:**
  - `fs_flow_21_changed_motion_token_is_a_patch`: *Given* Lend after E01 with the push duration in the motion tokens file changed from 250 to 200 ms, *when* an asset flow on that file runs to `done`, *then* `lend.loans` has a new patch version whose asset hash is the file's new hash, and both targets' motion units changed.

### Before the green light

#### FS-FLOW-22 Verify on the flow's drafts, and the reviser's bounded loop

The `g2` phase runs Verify on each held draft in freeze order ([07-gates.md](07-gates.md)): G2's program layers, the draft's scenarios in the reference interpreter, the replay of its operations, the mutation report, and the judges. A blocking result sends the draft to the reviser with the findings, then to Verify again; the reviser's attempts are bounded by the project's configuration ([06-ir-writing.md](06-ir-writing.md)), and past the bound the flow waits for a person (`unblock`, with the blocking findings in words), never fails ([FS-PRIN-12](00-principles.md)). Verify passes on a draft only when no layer blocks and the draft's operations replay to its bytes. An open question of the reviser or the brief on a draft stops Verify on that draft until answered.

- **Source:** decisions 0113 (Verify), 0184 (`gate/asked-change`, reviser's attempts bound the loop); old docs `docs/sherpa.md` §6.3; principle FS-PRIN-12.
- **Acceptance:**
  - `fs_flow_22_reviser_bound_ends_in_a_wait`: *Given* a recording in which the reviser never fixes a blocking diagnostic of `lend.friends`, *when* the flow runs, *then* after the configured attempts it exits 3 with an `unblock` wait naming the diagnostic, and the flow is still open.

#### FS-FLOW-23 The judges' questions, and a change asked on another file

Each finding of G2's judges that does not block is a question for a person before the green light ([07-gates.md](07-gates.md)), answered with `finding.decide`: keep the IR ("answered by …") or change it. A "change" sends the draft back to the reviser, then Verify; it blocks (`gate/asked-change`, [07-gates.md](07-gates.md)) while the judge still raises it. A "change" on a question about another IR file than the reviewed draft adds that file to the flow: when it is frozen and no other flow holds it, the flow opens its next minor version (FS-FLOW-14) and its reviser makes the change; when another flow holds it, the flow waits (`unblock`) naming that flow. A question whose `about` names only brief entries is routed to a clarification link ([06-ir-writing.md](06-ir-writing.md)).

- **Source:** decision 0184; CR-1 §6 (judges' and reviser's questions about the brief); S2 report §8 (a change on a required file was not routed); new: the file joins the flow.
- **Acceptance:**
  - `fs_flow_23_change_on_a_required_file_joins_the_flow`: *Given* E04 with a judge question about `lend.domain`, *when* the person answers "change" with what to change, *then* `lend.domain` is opened at its next minor version, held by the flow, revised, and Verify runs on both drafts.
  - `fs_flow_23_keep_is_recorded_for_calibration`: *Given* E01's G2 judge question on LoanDetail, *when* the person answers with the scripted answer, *then* the answer is in the flow's clarified items and in the judges' calibration record.

#### FS-FLOW-24 Proposed scenarios of a file are answered as one group, most useful first

When Verify reports a blocking survivor on a changed element of a held feature ([FS-SEM-35](04-semantics.md)), the flow runs the mutation search on that draft ([FS-SEM-49](04-semantics.md) to [FS-SEM-56](04-semantics.md)) and, when it returns proposals or unkilled survivors, stages one packet per file: the gaps by element, the proposals in their rank order (most survivors killed first) with each one's steps in words and the survivors it kills, and the unkilled survivors. The flow waits for one act per file, `flow.acceptScenarios {id, ir, packet, accept, names?, equivalent?, change?}`:

- `accept`: `all`, or the proposals of the packet the person takes, by their IDs; the engine adds them to the draft in one recorded operation `by: scenario` ([06-ir-writing.md](06-ir-writing.md)), with the IDs and titles the person gives in `names` and otherwise the generated ones ([FS-SEM-52](04-semantics.md));
- `equivalent`: survivors the person declares equivalent, each with a reason (FS-FLOW-25);
- `change`: the person's words when the specification itself must change; the reviser makes it and Verify runs again.

A proposal the act does not accept leaves the file unchanged; nothing is taken or dropped by default. An act that accepts nothing, declares nothing and gives no `change` is refused (`flow/empty-act`, exit 2). After the act Verify runs again; a blocking survivor that no accepted proposal kills and no declaration covers still blocks, and the flow stages a new packet for that file with the proposals still open. Accepted proposals count as confirmed scenarios (FS-FLOW-19).

- **Source:** [FS-SEM-56](04-semantics.md) (owner, 2026-12-16: accepting a group, or part of it, is one act, most useful first); [06-ir-writing.md](06-ir-writing.md) (one operation `by: scenario`, names optional); plan §5 M3+ notes; [FS-SEM-52](04-semantics.md); principle FS-PRIN-07.
- **Acceptance:**
  - `fs_flow_24_group_is_ranked_and_one_act`: *Given* E01 with `lend.loans` written without its "sooner" scenarios and a blocking survivor on `sooner`, *when* the flow reaches the proposals packet, *then* the proposals are listed in rank order, and one `flow.acceptScenarios` with `accept: all` adds them all in one operation `by: scenario` and Verify passes.
  - `fs_flow_24_part_of_the_group_leaves_the_rest_open`: *Given* the same packet with three proposals, two of them needed to kill the blocking survivor, *when* the act accepts only the third, *then* one operation adds only that proposal, Verify still blocks, and a new packet lists the two others.
  - `fs_flow_24_empty_act_is_refused`: *Given* the same packet, *when* the act accepts nothing, declares nothing and gives no `change`, *then* it exits 2 with `flow/empty-act` and the draft is unchanged.

#### FS-FLOW-25 Declaring a survivor equivalent is part of the same act

A survivor named in `equivalent` with a reason is a declaration of the person for the draft's version ([FS-SEM-36](04-semantics.md)), written to `.sherpa/mutants/<id>.yaml` with the act's person, time and packet hash. The engine checks it at once by walks; a declaration the walks refute stays a survivor naming its counterexample, Verify still blocks, and the flow stages a new packet saying so. A declaration with an empty reason is refused (`mutant/reason`, exit 5).

- **Source:** [FS-SEM-36](04-semantics.md) ("as an act, as defined in 08-flows.md"); decision 0074.
- **Acceptance:**
  - `fs_flow_25_unrefuted_declaration_unblocks`: *Given* the reference app's five declared-equivalent survivors of `lend.loans` undeclared in a draft, *when* the act declares them with reasons, *then* `.sherpa/mutants/lend.loans.yaml` holds them with the person and the hash, and Verify no longer blocks on them.
  - `fs_flow_25_refuted_declaration_keeps_blocking`: *Given* a declaration for a survivor a walk tells apart, *when* the act is given, *then* Verify still blocks, and the next packet names the walk.

#### FS-FLOW-26 When sherpa proposes the green light

The flow stages the green-light packet only when it is ready: no question of the flow, its brief, its drafts' reviser or G2's judges is open; Verify passed on every held draft; G2's program layers passed on each; for a flow with links, the brief's current hash is confirmed, directly or carried, and, whenever the flow has a clarify link, has passed a clean harmonise pass ([05-interview-brief.md](05-interview-brief.md)); and every condition the evaluator could not confirm has an answer (FS-FLOW-27). Until then `flow.status` says why the green light is not proposed yet, in words, and no packet waits, so `flow.greenLight` is refused (`flow/not-waiting`). Readiness reads committed records only ([FS-REC-18](01-records.md)).

- **Source:** decision 0188 (greenLightReady); CR-1 §6 (the brief's hash passed harmonise); S5-05.
- **Acceptance:**
  - `fs_flow_26_not_proposed_with_an_open_judge_question`: *Given* E01 with its G2 judge question open, *when* `flow.status` is read, *then* `waiting` lists the question, no green-light packet exists, and `why` says the green light is not proposed yet.
  - `fs_flow_26_readiness_from_committed_records`: *Given* E01 ready for its packet, *when* every machine file is deleted and the status is read again, *then* the flow is still ready.

#### FS-FLOW-27 What the evaluator could not confirm is asked first

When the packet is staged, the evaluator runs on each held file ([07-gates.md](07-gates.md)); each thing it could not confirm on a file and version, and that no person answered for that file and version, becomes a question of the flow (`by: evaluator`): "the evaluator could not confirm that …; is it intended?", with `yes` (proposed) and `no`. Until each is answered, no packet waits. `yes` is kept and never asked again for that condition, file and version. When the last is answered, each `no` becomes a finding a person upheld on the draft ([07-gates.md](07-gates.md)), the reviser makes it and Verify runs; then the packet is staged again, and its clarified items list the answers. The evaluator never approves; it only makes the flow ask.

- **Source:** decision 0188 (questions `E-n`, default yes, the packet staged again); S4-11 (the evaluator, designed in, plan §6.2); principle FS-PRIN-07.
- **Acceptance:**
  - `fs_flow_27_evaluator_question_waits`: *Given* a recording in which the evaluator cannot confirm one condition on `lend.loans`, *when* the packet is staged, *then* the flow waits on one `evaluator` question with proposed `yes` and no packet waits.
  - `fs_flow_27_no_returns_to_the_reviser`: *Given* the same question, *when* the person answers `no` with words, *then* the reviser runs on `lend.loans` with an upheld finding and Verify runs before any new packet.

### The green light

#### FS-FLOW-28 The green light's packet is staged in a copy

The packet is computed in the flow's staging copy, made once per attempt with build caches linked, not copied. In the copy, in order: G2's program layers and the freeze of each held draft in freeze order (domain, port, feature, composition; providers first); the bump, range move, G2 and freeze of each dependent outside the flow that the new versions take out of its range, at the same level; the fates of the person's files (FS-FLOW-47); generation of every target the project has ([09-generation.md](09-generation.md)), except that a code flow that changes no IR file regenerates only its own target; G3 on every IR and target whose code hash has no verdict; G4 on every frozen composition containing a held file; the evaluator (FS-FLOW-27). Nothing reaches the project: the call, unit and check caches are shared, and the run log marks the copy's entries as staged. A step of this list that needs a person stops the staging and becomes a question (FS-FLOW-34, FS-FLOW-36). The packet's object and text are written to the flow's packets, and the flow waits for `flow.greenLight` on its hash.

- **Source:** decisions 0180 (the Result in a copy), 0186; S6-03 (stage once, build caches linked); old docs `docs/sherpa.md` §6.6 (the order in the copy); plan §3.10.
- **Acceptance:**
  - `fs_flow_28_staging_leaves_the_project_unchanged`: *Given* E01 ready for its packet, *when* the staging step runs, *then* only the flow record and its packets folder changed in the project, and the staging copy holds frozen copies of the eight files and both generated trees.
  - `fs_flow_28_dependent_is_bumped_at_the_same_level`: *Given* an intent flow on `lend.domain` whose minor change takes `lend.loans`'s range out, *when* the packet is staged, *then* the packet lists a new minor version of `lend.loans` with its range moved.

#### FS-FLOW-29 What the green-light packet says

The packet's object holds, and its hash covers: the flow; the attempt; each IR file it freezes with version, content hash and level, in freeze order; each target's code hash per IR file ([FS-GEN-15](09-generation.md)); the confirmed brief's hash, if any; what was **clarified** during the flow, in the order a person met it, each item with its source, question, answer and **provenance** (a person's answer, a brief statement, a team rule, a convention, the decision log, a pack, a program's check); what **no judge read** (per file, the elements with no origin, and whether it is a composition); the fates of a person's files; the results of G3 and G4 in the copy; the evaluator's answers; and, for a rename, every locked scenario it changes. Its text says, in this order and under [07-gates.md](07-gates.md)'s language rules: what the change does (the request or intent in the person's words); what was clarified; what the green light freezes and generates and what the programs checked; what the evaluator asked; what no judge read; the references. Two stagings of equal inputs give equal bytes.

- **Source:** decisions 0183 (the green light names IR versions and targets), 0186 (clarified, provenance, unread, the order of the text); owner (2026-12-16: the green light names each IR version and code hash it authorizes); CR-1 §6 (clarifications listed).
- **Acceptance:**
  - `fs_flow_29_packet_names_versions_and_code_hashes`: *Given* E01's packet, *when* its object is read, *then* it lists the eight files with versions and content hashes in freeze order and a code hash for every file and target, and the clarified items hold the clarify answers, the harmonise answer and the judge answer of FS-APP-32 with their provenance.
  - `fs_flow_29_packet_is_deterministic`: *Given* two equal copies of E01 ready for the packet, the same clock and seed, *when* each stages it, *then* the two packets' bytes and hashes are equal.

#### FS-FLOW-30 No packet with an open question

The packet is never staged, and `flow.greenLight` is refused, while any question of the flow, its brief, its drafts' reviser or G2's judges on its drafts is open (`packet/open-question`, exit 5). A question of the brief that the brief lets close at a later gate is asked here too when it concerns the flow's files, since after the green light only programs run.

- **Source:** decision 0186 ("No open question"); S2 report §8 (S2-04: the brief's question shown first).
- **Acceptance:**
  - `fs_flow_30_open_question_refuses_the_green_light`: *Given* a flow whose packet was staged and whose brief then gained an open question by an amendment in another flow, *when* `flow.greenLight` is given on the staged hash, *then* it exits 5 with `packet/open-question`.

#### FS-FLOW-31 The green light act writes one approval record

`flow.greenLight {id, packet}` checks the packet as FS-FLOW-11 says, then writes exactly one approval record `.sherpa/approvals/GL-<uuid>.yaml`: its title, the flow's ID and title, the attempt, the packet's hash, each IR file with version and content hash, each code hash per IR and target, the targets, the confirmed brief's hash if any, and the act (the person, the time, and the signature when the project signs, [13-targets-release.md](13-targets-release.md)). It then records the green light in the flow record. It writes nothing else: the apply is the next machine step (FS-FLOW-32). A green light is the only approval a flow writes; no gate G1 to G4 has an approval of its own, and `gate.approve` on G1, G2, G3 or G4 is refused (`gate/flow-only`, exit 5).

- **Source:** decision 0183 (one record, `gate.approve` for G5 only); principles FS-PRIN-08, FS-PRIN-11; plan §3.11.
- **Acceptance:**
  - `fs_flow_31_one_record_per_attempt`: *Given* E01 at its packet, *when* the green light is given, *then* exactly one new file exists under `.sherpa/approvals/`, naming the flow, the packet's hash, eight IR versions with content hashes and sixteen code hashes.
  - `fs_flow_31_gate_approve_is_refused_for_g2`: *Given* the same project, *when* `gate.approve` is called for G2 on `lend.loans`, *then* it exits 5 with `gate/flow-only`.

#### FS-FLOW-32 After the green light only programs run: the apply

The step after a green light is `apply`, and no person acts in it. It checks that the flow is not behind (else FS-FLOW-56), reuses the attempt's staging copy when the copy's inputs are those the packet was staged from (else stages it again from the caches, with no model call paid twice), and runs the attempt's programs again in it: the tool layers of G3 and G4 on the bytes to be applied. When every program passes and every IR version and code hash equals the approval's, it records, in the copy, each freeze with the approval's ID ([FS-IR-71](02-ir.md)) and each G3 verdict naming the flow and its green light ([07-gates.md](07-gates.md)), copies the person's files of a code flow to `.sherpa/changes/CH-<uuid>/before-apply/`, and applies the files that differ to the project in one journaled apply with the flow record first ([FS-REC-17](01-records.md)). The flow is then `done`, with what it froze listed in its attempt. Only the caches and the run log come back from a copy that was not applied.

- **Source:** decisions 0180 (apply in a copy, swapped in whole, before-apply), 0183, 0187 (programs only after the green light); S6-03 (one copy per attempt); plan §3.10, §3.11 (the spine ends with apply and G4).
- **Acceptance:**
  - `fs_flow_32_apply_makes_no_model_call`: *Given* E01 after its green light and a provider that refuses every call, *when* `flow.next` runs the apply, *then* it exits 0, the flow is `done`, the eight files are frozen with the approval's ID, and two generated trees and their locks are in the project.
  - `fs_flow_32_verdicts_name_the_green_light`: *Given* the same run, *when* the G3 verdict records are read, *then* there is one per IR and target, and each names the flow and its green light.

#### FS-FLOW-33 An approval authorizes only what it names

An approval counts only for the IR versions, content hashes and code hashes it names and only for its attempt. A freeze whose content hash, or a G3 verdict whose code hash, is not named by the approval of the flow that makes it is refused (`approval/mismatch`, exit 5), and the apply applies nothing. When a later attempt of the same flow reaches its packet, the earlier approval authorizes nothing in it, and the flow waits for a new green light.

- **Source:** principle FS-PRIN-08 ("the first one authorizes nothing more"); decision 0183; S1-12.
- **Acceptance:**
  - `fs_flow_33_code_hash_mismatch_applies_nothing`: *Given* E01 after its green light and a tool recording whose Android `format` run at the apply gives a unit other bytes than at staging, *when* the apply runs, *then* it reports `approval/mismatch`, the project is byte-identical to before apart from the flow record, and the flow has a `failure` question.

#### FS-FLOW-34 A program's failure becomes a question; the project does not change

A program that fails while the packet is staged or while it is applied (generation beyond its repair bounds, a build, a test, a layer of G3 or G4, an approval mismatch) changes nothing in the project but the flow record ([FS-GEN-20](09-generation.md)). The flow gets a question (`by: failure`) that says what failed, in words, and asks what should change: `spec` (the specification: the failure becomes a finding a person upheld on the flow's draft, the reviser makes it, Verify runs, and a new packet is staged), `hand` (code people own: the flow waits for the person to change it and run `flow.next`), or `pack` (the pack: the flow waits the same way). The engine proposes one from what failed. `spec` on a flow with no draft left is refused (`failure/no-draft`, exit 5). A failure after a green light ends that attempt; the next packet starts a new attempt and needs a new green light.

- **Source:** decision 0187; principle FS-PRIN-08; T1, T2; plan §3.11 ("failures after the green light are questions").
- **Acceptance:**
  - `fs_flow_34_failure_after_green_light_is_a_question`: *Given* E08: E01 after its green light, and a tool recording in which the Android test of `lend.friends` passes when the packet is staged and fails when it is applied, *when* the apply runs, *then* the project is byte-identical to before apart from the flow record, the flow waits on a `failure` question naming the test, and attempt 1's approval authorizes nothing more.
  - `fs_flow_34_second_attempt_needs_a_second_green_light`: *Given* the same flow, *when* the person answers `hand`, the recording's next test run passes and `flow.next` stages the packet again, *then* the flow waits for `flow.greenLight` on a new hash, and after it `.sherpa/approvals/` holds two records for the flow, one per attempt.

#### FS-FLOW-35 What is not a program's failure

A refusal (exit 5), a cancellation (exit 4, FS-FLOW-58), a paused provider (exit 4, [FS-MODEL-28](11-models.md)), a crash, a base that moved (FS-FLOW-56) and a stale packet are not failures of the attempt: they ask no `failure` question, leave the attempt as it was, and are resolved by what their own rule says.

- **Source:** decision 0187 ("what is not a program's failure"); S2 report (S2-05: a crash during staging became a question; only a program's failure does now).
- **Acceptance:**
  - `fs_flow_35_cancel_during_staging_asks_nothing`: *Given* E01 staging its packet, *when* the step is cancelled during generation, *then* it exits 4, no question is added and the next `flow.next` stages again from the caches.

#### FS-FLOW-36 Code people own that the new code would rewrite: keep, accept, adapt

When staging escalates a person unit ([FS-GEN-37](09-generation.md)), it stops in its copy and the flow asks one question per file (`by: personCode`), naming the unit, the escalation and the proposal's place: `keep` (the person's code stays; the specification changes so that the code holds: as `spec` in FS-FLOW-34), `accept` (the code the engine proposes replaces the person's at the next staging, recorded with the person's answer as the decision on the unit), or `adapt` (the person changes their code, then runs `flow.next`). An escalation `outside` or `gone` has no `keep`. The proposed answer is `keep` for a `unit` that fails its new contract, and `accept` for a seed. No question of this kind is asked after the green light's apply has started: the staging asks it before. Each answer is recorded in the unit's record ([FS-GEN-36](09-generation.md)) with the act.

- **Source:** decisions 0187 (code people own, T2), 0090 (escalation kinds); [FS-GEN-37](09-generation.md) (the answers and their limits are in 08).
- **Acceptance:**
  - `fs_flow_36_escalation_asks_per_file`: *Given* E09 after the adoption, and an intent flow on `lend.loans` whose new version fails the adopted unit's contract, *when* the packet is staged, *then* the flow waits on one `personCode` question with `keep`, `accept`, `adapt` and proposed `keep`, and no packet waits.
  - `fs_flow_36_accept_takes_the_proposal`: *Given* the same question, *when* the person answers `accept`, *then* the next staging puts the proposal's bytes in place, the unit record is retired with the answer, and the packet lists the file as the engine's.

#### FS-FLOW-37 G4 belongs to the attempt; a flow ends at `done`

G4 on every frozen composition containing a held file runs in the staging copy, before anything is applied (FS-FLOW-28, FS-FLOW-32), so a G4 that fails is a failure of the attempt (FS-FLOW-34). A flow never writes the release record and never runs G5 ([13-targets-release.md](13-targets-release.md)). A flow is `done` when its apply is complete; a `done` flow takes no act and no step.

- **Source:** decision 0170 (G5 stays outside, a flow ends at G4); old docs `docs/sherpa.md` §6.6 (a G4 that fails stops the preparation); plan §3.11.
- **Acceptance:**
  - `fs_flow_37_g4_failure_applies_nothing`: *Given* E01 at staging, and a recording in which `lend.app`'s declared facts on iOS miss the contacts usage key, *when* the packet is staged, *then* the flow waits on a `failure` question naming G4's layer and the project's generated folders do not exist.

### The code flow

#### FS-FLOW-38 A code flow starts from a diff of one target's generated code

A `code` flow with entry `diff` names a target and a unified diff whose paths are relative to the target's root (with or without the `a/` and `b/` prefixes; a path starting with the root is reduced to it). The engine keeps the diff in `.sherpa/changes/CH-<uuid>/diff.patch`, finds from the target's lock the units the diff touches and the IR files they belong to, and reads the person's bytes **as they are on disk**: in place, the edit must already be in the files when the flow starts. A diff touching no unit of the lock, or only test units, is refused (`diff/no-unit`, exit 5). A touched program unit takes part in reading the diff, but only model units ever keep a person's bytes (FS-FLOW-44, FS-FLOW-50). The flow's held IR file is the feature the touched model units belong to; when the touched code belongs to no feature or to several, the flow goes at once to the exception packet (FS-FLOW-48).

- **Source:** decisions 0060–0064 (the backport), 0170; old docs `docs/sherpa.md` §6.4 ("the diff and the bytes on disk"); observed behaviour (ts-oracle-2 `src/core/backport/loop.ts`: code of a non-feature or of several features is out of the loop's reach).
- **Acceptance:**
  - `fs_flow_38_diff_finds_its_feature`: *Given* Lend after E01 with an edit of the iOS LoanList view file written to disk, *when* E06's code flow starts with its diff, *then* the record names `lend.loans` as held, the touched unit and the target `ios`.
  - `fs_flow_38_test_only_diff_is_refused`: *Given* a diff touching only a generated test file, *when* a code flow starts, *then* it exits 5 with `diff/no-unit`.

#### FS-FLOW-39 The person's files are held while the flow is open

A code flow started in place records the hash of each file of its diff at its start and holds them until its apply is done or it closes: generation outside the flow, and the staging of another flow, leave them as they are, and the units are `in-change` for drift ([09-generation.md](09-generation.md)). The flow's own staging and apply put the engine's bytes back only in its own files, as their fates say. When a held file's bytes change after the start, every step that reads the person's code waits: the flow asks (`by: edit`) "your edit changed since the flow started: take the files as they are now?", with `yes` and `no` and no proposed answer; `yes` records the new hashes and reruns from the first step that read them, `no` waits (`unblock`) until the bytes are back.

- **Source:** S1-05 (held files, `edit-changed`); observed behaviour (ts-oracle-2 `src/core/backport/hold.ts`: held in place only, released at the Result or the close); new: the confirmation is a question.
- **Acceptance:**
  - `fs_flow_39_generation_leaves_held_files`: *Given* E06 open with its iOS file held, *when* `generate` runs on iOS outside the flow, *then* that file keeps the person's bytes.
  - `fs_flow_39_changed_edit_asks`: *Given* E06 after its reader's questions, *when* the held file is edited again and `flow.next` runs, *then* it exits 3 with an `edit` question, and after `yes` the reader runs again on the new bytes.

#### FS-FLOW-40 The route: token, neutral, backport, each rung recorded

A code flow tries, in order, and records each rung tried with its result: **token** (the whole diff is a change of values a design-token asset lowers to, FS-FLOW-41); **neutral** (after the reader's questions and the person's intent says it changes no behaviour, or the checks on the code find that the frozen specification holds on the person's code, FS-FLOW-46); **backport** (intent, scenarios, revision, checks, FS-FLOW-42 to FS-FLOW-45). A rung refused says why, and the flow goes to the next. Seeds and units that people keep are not rungs of the route: they are fates chosen in the flow (FS-FLOW-50).

- **Source:** old docs `docs/sherpa.md` §6.4 (the ladder of rungs); decisions 0112, 0189; plan §3.11.
- **Acceptance:**
  - `fs_flow_40_rungs_are_recorded`: *Given* E06, *when* it reaches its green light, *then* the record lists the token rung refused with its reason and the route `backport` taken after the cross-platform proposal was accepted.

#### FS-FLOW-41 The token route ends in an asset change

The token rung holds when every file the diff touches is a unit lowering a design-token asset and the changed values are values of that asset: the engine computes the asset values the person's bytes imply and proves, in a staging copy, that rendering with them reproduces the person's bytes exactly. The asset is the person's file ([FS-IR-80](02-ir.md)), so the engine does not write it: the flow waits (`unblock`) with the exact values to change in it (each `before → after`). When the asset holds those values, the flow goes on as an asset flow (FS-FLOW-21) in the same record: a patch version records the new hash, Verify, the packet (which regenerates every target), the green light. If a value the flow names was changed otherwise in the asset meanwhile, the packet is refused (`token/changed`, exit 5) and the flow asks again.

- **Source:** decision 0112 (the token route), S1-13 (the project's tokens file is never written for the proof); [FS-REC-03](01-records.md) (human files are never rewritten); Q-FLOW-1.
- **Acceptance:**
  - `fs_flow_41_token_edit_names_the_asset_values`: *Given* Lend after E01 and an iOS edit of the push duration's generated constant from 250 to 200 ms, *when* the code flow runs, *then* the token rung holds, the flow waits naming the asset, the key and `250 → 200`, and the asset file is unchanged.
  - `fs_flow_41_after_the_asset_edit_both_targets_change`: *Given* the same flow, *when* the asset is edited as named and the flow runs to `done`, *then* `lend.loans` has a patch version and the Android motion unit holds 200 ms.

#### FS-FLOW-42 The backport: the reader, the answers, the intent

The `diff` phase's reader step calls the `diffReader` role ([11-models.md](11-models.md)) in isolated context on the diff and the feature's vocabulary (label `flow.read:<flow>:<n>`): it returns at most five questions in behaviour words, each with two to four options and a proposed answer, with no data, when or then, and passing the packet language; a program refuses the rest and says so. The flow waits on the `reader` questions (`flow.answer`), then on `flow.intent {id, text, neutral?}`: the person's intent in their own words, refused when it repeats eight consecutive words of the reader's texts outside a quoted question (`intent/copied`, exit 5). `neutral: true` says the person means no change of behaviour. The intent is a recorded answer, kept in the flow record and the feature's decision log, and opens a round; a later intent opens the next round. The reader's reads are bounded (`limits.readerReads`, 3); the bound ends in the exception packet, never in a stop.

- **Source:** decisions 0060–0064; old docs `docs/sherpa.md` §6.4 steps 1–3; observed behaviour (ts-oracle-2 `src/core/backport/reader.ts`: at most five questions, the rest refused); principle FS-PRIN-12.
- **Acceptance:**
  - `fs_flow_42_reader_questions_are_bounded_and_clean`: *Given* a recording in which the reader returns seven questions, one naming a date, *when* the reader step runs, *then* the flow asks at most five, none naming a date, and the record lists the refused ones with reasons.
  - `fs_flow_42_copied_intent_is_refused`: *Given* E06 after the reader's answers, *when* the intent repeats nine words of a reader's option, *then* it exits 5 with `intent/copied`.

#### FS-FLOW-43 Backport scenarios and their confirmation

After an intent that is not neutral, the scenario writer, seeing only the intent and the feature's vocabulary, proposes scenarios in a copy. A program keeps only those that fail, or cannot run, on the last frozen version (they tell the intent apart) and drops the rest, saying so. When at least one is kept, the flow opens the feature's next minor version (FS-FLOW-14) and adds them by recorded operations, then stages the scenarios packet and waits for its confirmation (FS-FLOW-19). When none is kept, the scenario writer runs again, within its bound ([06-ir-writing.md](06-ir-writing.md)); past the bound, the exception packet. Then the reviser makes the draft hold the confirmed scenarios.

- **Source:** decision 0062 (C1: only scenarios that discriminate); old docs `docs/sherpa.md` §6.4 steps 4–6.
- **Acceptance:**
  - `fs_flow_43_non_discriminating_scenarios_are_dropped`: *Given* a recording whose scenario writer proposes two scenarios, one passing on the frozen `lend.loans`, *when* the step runs, *then* only the other is added, the draft is opened at 0.2.0, and the record lists the dropped one.

#### FS-FLOW-44 The checks on the person's code

The `check` step stages the draft as if frozen (or the frozen version, when the route has no draft), with the oracles the engine computes, in a staging copy: program units are rendered again, the model units the diff touched keep **the person's bytes**, and the target is built and its tests run. A draft whose own scenarios fail does not get this far. The step passes only when the new scenarios hold on the person's code (C2), the existing scenarios hold (C3), and the draft's walks hold on it ([04-semantics.md](04-semantics.md)). A build failure, or a new scenario that fails on the person's code, is a disagreement: the flow asks (`by: failure`) as FS-FLOW-34 says, with `spec`, `hand` and `pack`. Backporting before these checks pass is refused (`backport/unchecked`, exit 5).

- **Source:** decisions 0062, 0063 (C2 blocks; backport before the checks refused); old docs `docs/sherpa.md` §6.4 step 7.
- **Acceptance:**
  - `fs_flow_44_person_bytes_are_checked`: *Given* E06 after its revision, *when* the check step runs with recorded tools, *then* the built iOS unit has the person's bytes and the step records C2, C3 and walks as passed.

#### FS-FLOW-45 Divergences: one question per group

When the checks show scenarios or walks where the person's code and the draft differ, the engine takes the first differing step of each, groups them by cause (same screen and state, same action, first field that differs), and asks one question per group (`by: divergence`) in one sentence: "in this situation the code does X; by the confirmed intent it should do Y; which holds?", with `code` (the code holds: the intent grows, a new round from the intent), `intent` (proposed: the intent holds, the person's code is wrong there and is regenerated) and `platform` (only on this platform: the reviser adds a variance to the draft, [FS-IR-82](02-ir.md), and the person's file is kept as a person unit with reason `platform-quirk`, FS-FLOW-50). A group closed by `intent` or `platform` stays closed in later rounds.

- **Source:** old docs `docs/sherpa.md` §6.4 step 8; observed behaviour (ts-oracle-2 `src/core/backport/loop.ts`: groups closed in an earlier round stay closed); decision 0064.
- **Acceptance:**
  - `fs_flow_45_one_question_per_group`: *Given* a recording in which three scenarios first differ at the same LoanDetail state on the same action, *when* the check step ends, *then* the flow asks exactly one `divergence` question with proposed `intent`.

#### FS-FLOW-46 The neutral route asks the cross-platform question first

When the person's intent is neutral, or the checks find that the frozen specification holds on the person's code (nothing a scenario or walk sees changed), the route is `neutral`. Before its packet, one step calls the `diffReader` role with the cross-platform prompt (label `flow.crossPlatform:<flow>`): whether the edit adds something a user notices; the behaviour in platform-neutral words; when the IR's vocabulary can say it, how the specification would and how each target's pack lowers it; when it cannot, the missing extension. Nothing a user notices: no question, and the fate is chosen as FS-FLOW-47 says. A proposal is a question (`by: crossPlatform`): `accept` (proposed: the flow becomes a backport of the proposal: the feature opens its next minor version, the proposal is a change a person asked for on it, the reviser writes it before the checks read the draft) or `refuse` (the edit stays on this platform: fate `platform-only`, reason `platform-quirk`). A vocabulary gap is a question too: `keep` (proposed: the edit stays on this platform and the extension is written to `.sherpa/followups/CH-<uuid>.yaml`, never applied) or `set aside` (the edit is not kept).

- **Source:** decision 0189 (S2-07); P-G, OD-15; plan §3.11 (the cross-platform proposal comes before a platform-only exception).
- **Acceptance:**
  - `fs_flow_46_accepted_proposal_becomes_a_backport`: *Given* E06, an iOS edit that adds a light tactile feedback when a loan is saved, *when* the cross-platform question is answered `accept`, *then* `lend.loans` is opened at its next minor version, the reviser adds the feedback in neutral words, and after the green light the Android loans unit changed.
  - `fs_flow_46_vocabulary_gap_writes_a_followup`: *Given* a recording whose proposal says the IR cannot say the edit, *when* the person answers `keep`, *then* `.sherpa/followups/<flow>.yaml` names the missing extension and no pack or schema file changed.

#### FS-FLOW-47 What becomes of the person's files

At the packet, each file of a code flow's diff has a fate, shown in the packet and bound by its hash: **start** (the feature's new version changes the unit: the implementer writes it from the person's bytes, [FS-GEN-34](09-generation.md)); **reverted** (the engine's bytes come back: the specification does not change what it does and the edit is not kept); **kept** (the edit stays as a person unit on this platform, FS-FLOW-50). A backport gives `start` to every touched unit whose key changes and `reverted` to the others; a neutral route gives `kept` when the person chose to keep the edit on this platform and `reverted` when they set it aside; a token route gives `reverted`, since the regenerated unit equals the person's bytes. A neutral route whose fate is not yet chosen asks (`by: personCode`): "keep this edit on ios only, or set it aside?", with no proposed answer.

- **Source:** S1-06 (fates `kept`, `start`, `reverted`); old docs `docs/sherpa.md` §6.4 (fates by status); principle FS-PRIN-07 (no fate taken by default).
- **Acceptance:**
  - `fs_flow_47_neutral_fate_is_asked`: *Given* a neutral code flow whose cross-platform step found nothing a user notices, *when* `flow.next` runs, *then* the flow asks the fate question with no proposed answer.

#### FS-FLOW-48 The exception packet

A code flow stages an exception packet, in words (why, what stays open, the choices), when: the touched code belongs to no feature or to several (FS-FLOW-38); or a model-only bound of the flow is spent (the reader's reads, the scenario writer's attempts with nothing kept, the reviser's attempts). It waits for `flow.decide {id, choice, packet}`: `continue` (with a draft: the flow goes on to Verify with the draft as it is, and open divergence groups close as `intent`; with no draft: the route becomes `neutral` and FS-FLOW-46 and FS-FLOW-47 follow), `park` (FS-FLOW-53) or `close` (FS-FLOW-55). No number of rounds or questions raises an exception packet.

- **Source:** old docs `docs/sherpa.md` §6.4 (exit to an exception packet, `freeze`, `close`, `park`); S1-06, S1-14; decision 0189 (limits); principle FS-PRIN-12 (no cap on questions; model-only bounds end in a wait).
- **Acceptance:**
  - `fs_flow_48_code_of_two_features_goes_to_the_exception_packet`: *Given* Lend after E01, *when* a code flow starts with an Android diff touching model units of both `lend.loans` and `lend.friends`, *then* the flow waits for `flow.decide` on an exception packet whose reason says the code belongs to two features.
  - `fs_flow_48_many_rounds_raise_no_exception`: *Given* a backport whose person answers `code` to a divergence in five rounds in a row, *when* each round ends, *then* no exception packet is staged and each round asks for a new intent.

#### FS-FLOW-49 A code flow reaches the green light only from a settled route

A code flow stages its green-light packet only when its route is settled: a backport whose checks passed and whose divergence groups are all closed; a neutral route with every file's fate chosen; or a token route whose asset holds the named values. Each staging computes the fates into the packet.

- **Source:** decision 0170 ("flow B reaches `g2` only from `ready`, `neutral` or `token`"); decisions 0062, 0063.
- **Acceptance:**
  - `fs_flow_49_open_group_holds_the_packet`: *Given* a backport with one divergence question open, *when* `flow.status` is read, *then* no packet waits and `waiting` lists the divergence question.

### Code people keep

#### FS-FLOW-50 Adoption happens in a code flow, under its green light

A person keeps their own bytes in place of a generated model unit only through a code flow: a file with fate `kept` (FS-FLOW-47), or a divergence answered `platform` (FS-FLOW-45). Before the packet the flow asks, per kept file (`by: personCode`), at which rung: **unit** (it stays, with a reason from `pack-gap`, `model-capability`, `platform-quirk` or `neutral`, and an owner the person names; `ir-gap` is refused, since that is a backport) or **seed** (it stays until a regeneration of the IR passes its checks on it, then gives way); no rung is proposed. The staging checks the bytes against the IR's checks ([FS-GEN-28](09-generation.md)) and, for a seed, that a cold generation of the IR passes ([FS-GEN-39](09-generation.md)); a failure is a `failure` question. The green light's apply writes the person unit's lock entry, record and canonical copy ([FS-GEN-36](09-generation.md)), with the green light as the act that adopted it. Template, data and test units are never adopted (`hand/not-model-unit`, exit 5).

- **Source:** decision 0090 (rungs seed and unit, reasons, the record); [FS-GEN-36](09-generation.md) to [FS-GEN-38](09-generation.md); principle FS-PRIN-08 (the release and a G0 acceptance are the only acts outside flows); new: adoption is a fate under the green light.
- **Acceptance:**
  - `fs_flow_50_e09_adopts_the_due_badge_text`: *Given* E09, a code flow on the iOS due-badge view text answered `platform` and rung `unit` with reason `platform-quirk` and owner the test identity, *when* it runs to `done`, *then* the lock says `origin: person`, `.sherpa/units/ios.yaml` names the green light as the act, and the canonical copy has the file's bytes.
  - `fs_flow_50_ir_gap_is_refused`: *Given* the same question, *when* the reason `ir-gap` is given, *then* it exits 5 naming `hand/ir-gap` and the question stays open.

#### FS-FLOW-51 An escalation outside a flow is settled by a code flow on that file

When a generation outside a flow escalates a person unit ([FS-GEN-37](09-generation.md)) it applies nothing and names the escalation. The person settles it by starting a `code` flow with entry `unit` on that file: the flow holds the unit's IR file without opening a version, asks the `personCode` question of FS-FLOW-36 at once, and then: `accept` and `adapt` go to the green light with the IR unchanged (its packet regenerates the unit, or takes the adapted bytes as the unit's renewed record); `keep` opens the IR's next minor version and goes through the reviser and Verify, as a spec change. There is no act on a person unit outside a flow.

- **Source:** Q-GEN-1 (decided: the person settles it by starting a flow); decision 0187 (`hand.decide` no longer asked of a flow); new: the entry `unit`.
- **Acceptance:**
  - `fs_flow_51_escalation_flow_accepts`: *Given* E09 after the adoption and a `generate` outside a flow that escalated the unit with `contract`, *when* a code flow with entry `unit` is started and `accept` is answered and the green light given, *then* the unit is the engine's again, its record is retired, and no version of `lend.loans` was opened.

#### FS-FLOW-52 The cap on person units is a question of the flow

When an attempt would leave more person units for one IR file and target than the project allows (`limits.personUnits`, 2 when the configuration says nothing), the staging asks (`by: cap`): "keep N person units for <file> on <target>?", with `yes` and `no` and no proposed answer. `yes` records the raised cap for that file and target in `.sherpa/units/<target>.yaml` with the act, and G4's person-unit condition reads it ([07-gates.md](07-gates.md)); `no` returns to the fate questions of the flow. The cap limits code people keep, never questions or cost.

- **Source:** Q-GEN-7 (decided: the cap is a G4 condition, the act that raises it is in 08); old docs `docs/sherpa.md` §6.9 (`hand cap`, `limits.personUnits` 2).
- **Acceptance:**
  - `fs_flow_52_third_unit_asks`: *Given* Lend with two person units for `lend.loans` on iOS, *when* a code flow would keep a third, *then* the staging asks the `cap` question, and after `yes` the units record holds the cap 3 for `lend.loans` on iOS.

### Park, resume, close, behind, rebase, cancel

#### FS-FLOW-53 Park

While a flow waits for a person, `flow.decide {id, choice: park}` parks it: its state becomes `parked`, it keeps its drafts, its held files and its staged packets, the step it waited at is recorded, and nothing of it runs. Its held files stay held: another flow on them is refused (`flow/held`) naming the parked flow. A parked flow never waits on a timer and is never parked, answered or closed by time ([FS-PRIN-07](00-principles.md)). `flow.status` shows `waiting` with `flow.resume`.

- **Source:** S1-14 (park as a resumable state), OD-15; decision 0160 (nothing by time); plan §3.11 ("`park` is a resumable state"); Q-PRIN-1.
- **Acceptance:**
  - `fs_flow_53_parked_flow_holds_its_files`: *Given* E07 at its exception packet, *when* `park` is decided, *then* the flow is `parked` and an intent flow on `lend.loans` is refused with `flow/held` naming E07's flow.

#### FS-FLOW-54 Resume

`flow.resume {id}` on a parked flow returns it to the wait it was parked at, with its drafts and files as they are; a packet staged before the park whose inputs changed is stale and is staged again. `flow.next` on a parked flow runs nothing and exits 3 naming `flow.resume`. A resumed flow that fell behind while parked waits for `flow.rebase` first.

- **Source:** S1-14; old docs `docs/sherpa.md` §6.4 (`flow.resume` returns to the decision); observed behaviour (ts-oracle-2 `src/core/flow/flow.ts`: a parked flow is resumed to the decision it was parked at).
- **Acceptance:**
  - `fs_flow_54_resume_returns_to_the_decision`: *Given* E07 parked at its exception packet, *when* `flow.resume` is given, *then* the flow waits again for `flow.decide` on the same packet's hash.

#### FS-FLOW-55 Close

While a flow waits for a person, `flow.decide {id, choice: close}` closes it in one journaled apply: every held draft goes back to its last frozen version by a recorded operation, and a held draft with no frozen version is removed with its operation log; the held files of a code flow are released and keep the person's bytes (drift reports them, [FS-GEN-17](09-generation.md)); the brief, its links and the decision log keep what people said; the flow's state becomes `closed` with the outcome in words. A flow whose apply has started cannot be closed (`flow/applied`, exit 5).

- **Source:** old docs `docs/sherpa.md` §6.4 (`close` reverts the drafts by a recorded operation); plan §3.11 ("`close` reverts the drafts"); observed behaviour (ts-oracle-2 `src/core/backport/loop.ts`: close reverts the drafts and releases the files).
- **Acceptance:**
  - `fs_flow_55_close_reverts_drafts`: *Given* E04 at its scenarios packet, *when* `close` is decided, *then* `lend.loans` is the frozen 0.1.0 again, its operation log ends with the revert, the flow is `closed`, and a new flow on `lend.loans` may start.
  - `fs_flow_55_closed_creation_removes_new_drafts`: *Given* E01 after its domain kind is written, *when* `close` is decided, *then* `lend.domain`'s draft and operation log are gone, and the brief and its links are unchanged.

#### FS-FLOW-56 Behind

Before its apply, a flow is behind when a frozen file of its base moved (a new version, a changed hash, a version gone) other than by its own work, or when its branch's base commit moved. `flow.status` reports `behind` with the reason and waits for `flow.rebase`; it records nothing. The next write on the flow records it: a staged packet and the scenario confirmations of the moved files no longer count. A flow whose apply is done, and a closed flow, are never behind.

- **Source:** old docs `docs/sherpa.md` §6.7 (`behind`); S1-03 (the read reports, the write records); decision 0170.
- **Acceptance:**
  - `fs_flow_56_moved_base_is_behind`: *Given* E04 at its packet and a rename flow on `lend.domain` run to `done` in another copy and merged in, *when* `flow.status` is read, *then* it reports `behind` naming `lend.domain` and writes nothing.

#### FS-FLOW-57 Rebase

`flow.rebase {id}` takes the current frozen files as the new base, moves each draft's requirements to the new versions by recorded operations `by: rebase`, and returns the flow to the first act its base move voided: the scenario confirmation of a moved file, or the green-light packet. A rebase that would make a draft fail its checks leaves the flow in `ir` with the reviser next. The engine never merges a branch.

- **Source:** old docs `docs/sherpa.md` §6.7 (`flow.rebase`), S1-08.
- **Acceptance:**
  - `fs_flow_57_rebase_restages_the_packet`: *Given* the behind flow of `fs_flow_56_moved_base_is_behind`, *when* `flow.rebase` is given, *then* the base names the new `lend.domain` version, `lend.loans`' draft requires it, and the flow's next step stages a new packet.

#### FS-FLOW-58 Cancel

A cancel of a running step (`rpc.cancel`, or an interrupt of the CLI, [14-protocol.md](14-protocol.md)) stops it as [FS-MODEL-29](11-models.md) and [FS-GEN-44](09-generation.md) say: no call or tool run starts afterwards, the step stops between its parts with exit 4, applies nothing, and the flow stays at its last completed point with the step still marked running (FS-FLOW-64). The next `flow.next` runs the step again, answering from the caches what was accepted before the cancel. A cancel is never a failure (FS-FLOW-35) and never closes or parks the flow.

- **Source:** decisions 0114 as amended, 0196; old docs `docs/sherpa.md` §6.7 (cancellation); [FS-MODEL-29](11-models.md).
- **Acceptance:**
  - `fs_flow_58_cancelled_apply_applies_nothing`: *Given* E01's apply running, *when* it is cancelled after its iOS G3 layer, *then* it exits 4, the project is byte-identical to before, and the next `flow.next` applies with no model call.

#### FS-FLOW-59 Done and closed are final

A `done` or `closed` flow takes no act and no step: every act is refused (`flow/finished`, exit 5) and `flow.next` runs nothing and exits 0. Its record stays as committed history; it holds no file and is never behind.

- **Source:** old docs `docs/sherpa.md` §6.7 ("a finished flow is never behind"); new: one refusal.
- **Acceptance:**
  - `fs_flow_59_finished_flow_refuses_acts`: *Given* E04 `done`, *when* `flow.intent` is given on it, *then* it exits 5 with `flow/finished`.

### Branches and worktrees

#### FS-FLOW-60 A branch, and no merge

`flow.start {…, branch: true}` in a git repository creates and checks out the branch `flow/<flow ID>` from `HEAD` before the record is written, and the base records its commit. The engine never merges, rebases with git, deletes or pushes a branch; integrating the flow's commits is the people's. A branch or worktree asked outside a git repository is refused (`flow/no-git`, exit 5).

- **Source:** old docs `docs/sherpa.md` §6.7 (branch, "the engine never merges and never removes worktrees"); decision 0170 (limits).
- **Acceptance:**
  - `fs_flow_60_branch_is_created`: *Given* Lend after E01 in a git repository, *when* an intent flow starts with `branch: true`, *then* `HEAD` is on `flow/<id>` and the base names the commit it started from.

#### FS-FLOW-61 A worktree

`flow.start {kind: code, …, worktree: <folder>}` refuses when `.sherpa/` or the target's root holds uncommitted files other than the edit's own (`worktree/uncommitted`, exit 5, naming them) or the folder exists (`worktree/exists`, exit 5). Otherwise it creates a git worktree at the folder on branch `flow/<flow ID>` from `HEAD`, applies the diff there under the target's root, keeps the applied patch in the flow's folder, computes the base in the worktree, and writes the flow record in the worktree. The main tree keeps a **stub** of the record, state `elsewhere`, with the worktree's folder, the flow's ID, title and held files: another flow in the main tree on those files is refused (`flow/held`). The engine never removes a worktree; when the flow is `done` or `closed` in the worktree, the stub says so after the people merge the branch.

- **Source:** S1-10 (worktree from `HEAD`, the stub); old docs `docs/sherpa.md` §6.7, §9.10; observed behaviour (ts-oracle-2 `src/core/change/change.ts`: `worktree/uncommitted`, existing folder refused, the stub `elsewhere`).
- **Acceptance:**
  - `fs_flow_61_worktree_from_head_with_a_stub`: *Given* Lend after E01 committed, *when* E06 starts with `worktree: ../lend-e06`, *then* the worktree exists on `flow/<id>` with the edit applied, its `.sherpa/changes/` holds the flow, and the main tree holds a stub `elsewhere` naming the folder.
  - `fs_flow_61_uncommitted_work_is_refused`: *Given* an uncommitted change to `.sherpa/config.yaml`, *when* the same start runs, *then* it exits 5 with `worktree/uncommitted` naming the file and nothing is created.

> **Note 2026-12-18 (M10): the worktree start.** `worktree` is a code flow's (`diff` or `unit`); with any other entry, or beside `branch`, it is `flow/entry` (exit 2). Outside a git repository it is `flow/no-git` (exit 5). The folder is read from the project's root when relative and must not exist (`worktree/exists`). Uncommitted work is what `git status --porcelain` names under `.sherpa/` and the target's root, untracked files included, minus the edit's own files and the machine files of 01 FS-REC-01 (never committed, whatever a `.gitignore` says yet). The worktree is created by `git worktree add -b flow/<id> <folder> HEAD`. The edit is carried in as the person made it: each file the diff names is copied from the main tree into the worktree under the target's root (the bytes the flow hashed; the diff's hunks are not re-applied), and the diff is kept as `diff.patch` beside the worktree's record. The worktree's record is the full record, `open`, with its base computed there and `worktree` naming the folder as given. The main tree's stub is the record with state `elsewhere`, `worktree`, the ID, kind, entry, title, author, brief, parameters and base, and of a code flow's state only its target and IR files (what it holds, FS-FLOW-05); questions, steps and attempts are the worktree's. Read in the main tree without the routing of FS-FLOW-62, a stub's status offers no step and waits with the words "The flow lives in the worktree <folder>; it goes on there." `flow.start` answers with the worktree's status. The person's edit stays in the main tree as it was; the engine commits nothing.

#### FS-FLOW-62 One server serves a flow in a worktree

A server started on a project serves the flows that live in its worktrees too (Q-FLOW-7, plan Q12): every flow method resolves the flow by its ID, and when the main tree holds only the stub, the call runs on the worktree the stub names, taking that tree's own writer lock. Every other method takes an optional `flow` parameter that scopes it to the tree the flow lives in (to read the worktree's IR, packets or generated code). The server runs on no folder that is not its project or a worktree a stub of its project names (`flow/not-mine`, exit 5). The CLI does the same with `--flow <id>`.

- **Source:** plan Q12 ("one server serving a flow in a worktree through a parameter … the plan leans to one server"); IDE follow-up F-06; old docs `docs/sherpa.md` §9.10 (a second server per worktree; the reserved `change` parameter).
- **Acceptance:**
  - `fs_flow_62_one_server_drives_the_worktree_flow`: *Given* E06 started with a worktree, *when* a client connected to the main tree's server drives it to `done` by `flow.status`, `flow.next` and its acts, *then* every write lands in the worktree, the main tree changes only in its stub, and `ir.read {flow}` returns the worktree's draft.
  - `fs_flow_62_foreign_folder_is_refused`: *Given* a stub edited outside the engine to name a folder that is not a worktree of the repository, *when* `flow.status` is called on it, *then* it exits 5 with `flow/not-mine`.

> **Note 2026-12-18 (M9, part 3):** the engine does not create worktrees yet (`flow.start` never writes a stub); the protocol serves the stub format: a call on a flow whose record in this tree is `elsewhere` with a `worktree` runs on that folder, with its writer lock, provided the folder is a git worktree (a `.git` file) holding `.sherpa/` whose main working tree is this project's; otherwise `flow/not-mine` (exit 5). A relative `worktree` is read from the project's root. The worktree's call shares the host's model runner, run log, call cache and installed packs. A `flow` scope naming no flow of this tree is `flow/unknown` (exit 2).

### Resumption and one writer

#### FS-FLOW-63 Acts and steps take the writer lock

Every machine step and every act takes the project's writer lock ([FS-REC-16](01-records.md)) for its whole write, so an act and a step never interleave: an act given while a step runs exits 4 (`write/locked`) naming the step; an act given after a step that changed what the person saw exits 5 (`packet/stale`). Reads of a flow answer during a step from what is on disk.

- **Source:** S1-04; CR-1 §3 ("hash binding refuses an act that raced a running step"); principles FS-PRIN-13, FS-PRIN-15.
- **Acceptance:**
  - `fs_flow_63_act_during_a_step_is_locked`: *Given* E01's staging step running in one process, *when* another process gives `flow.answer`, *then* it exits 4 naming the step, and `flow.status` answers at once with the step running.

#### FS-FLOW-64 A step is marked running before its work

A machine step writes its name as running in the flow record before its work and clears it in the write that records its result. A step found running (its process died, or was cancelled) runs again from its start; every model call it had made before is answered from the call cache ([FS-MODEL-24](11-models.md)), every unit that passed its checks from the unit cache, and work it had recorded (an operation, a written draft, a merged link) is recognised and not done again. A step that did its work and stopped before clearing its mark is counted done when the flow moves to another step or a person acts on what it asked; it is counted once. A failpoint sits at every model call, tool run and file write of every step.

- **Source:** decision 0182 (marked running; counted once; work not done again); plan §3.10, §4.3; principle FS-PRIN-14.
- **Acceptance:**
  - `fs_flow_64_resumed_step_pays_nothing_twice`: *Given* E01's IR writer step killed after its third kind's call answered and before the draft was written, *when* `flow.next` runs again, *then* the three calls come from the cache, the draft is written, and the step appears once in the record.

#### FS-FLOW-65 Every flow kind resumes at every failpoint

For each flow kind there is a reference run to `done`, and killing it at each failpoint in turn, then running `flow.next` or giving the interrupted act again until `done`, reaches the reference end: equal committed records (times and durations aside), no call paid twice, no temporary file left. The reference runs are E01 (creation with interview, proposals, clarification, harmonise, judge question, both targets), E03 (new feature), E04 (intent), E05 (rename), E06 (backport with cross-platform proposal), a token flow, a neutral flow kept on one platform, E08 (failure after the green light) and E09 (adoption). One test kills a real child process with SIGKILL during a step and during an apply.

- **Source:** decision 0182 (the six flows of the harness); S2 report §4 (all six pass); plan §4.3, E14; principle FS-PRIN-14.
- **Acceptance:**
  - `fs_flow_65_kill_at_every_failpoint_creation`: *Given* E01 and its reference end, *when* it is killed at each failpoint and resumed, *then* every end equals the reference end and the call log counts no call twice.
  - `fs_flow_65_kill_at_every_failpoint_backport`: *Given* E06 and its reference end, *when* it is killed at each failpoint and resumed, *then* every end equals the reference end.
  - `fs_flow_65_kill_at_every_failpoint_each_kind`: *Given* E03, E04, E05, the token flow, the neutral flow, E08 and E09 with their reference ends, *when* each is killed at each failpoint and resumed, *then* every end equals its reference end.
  - `fs_flow_65_real_sigkill_during_apply`: *Given* a child `sherpa flow next` running E01's apply, *when* it is killed with SIGKILL after the journal is written, *then* the next write finishes the apply and the project equals the reference end.

#### FS-FLOW-66 An act cut part way is finished, never given twice

An act that writes more than one file writes them in a fixed order, the flow record last, and the next write of the flow finishes an act it finds cut: an approval record of the flow's current attempt and packet that the flow record does not name is taken into it; an intent whose decision-log entry exists for this flow in these words and is not named by the record is taken into it; a turn appended to a link is not appended again. Giving the same act again after a stop records nothing twice: an act whose effect is already recorded answers with the recorded result.

- **Source:** decision 0182 ("a person's act cut part way is finished, not given twice"); principle FS-PRIN-14.
- **Acceptance:**
  - `fs_flow_66_green_light_cut_after_its_record`: *Given* E01's green light killed after the approval record is written and before the flow record, *when* the person gives the same green light again, *then* exactly one approval record exists for the attempt and the flow's next step is the apply.

### The inbox, notification and counts

#### FS-FLOW-67 Waiting questions outside a running step are visible to every client

Every open question of every open or parked flow is part of the project's state: a client that opens the project sees, without driving any flow, which flows wait for a person and on what (`workspace.state`, [14-protocol.md](14-protocol.md)). A flow living in a worktree is shown from its stub with the worktree's folder.

- **Source:** plan §7.6 (`workspace.state` at open; `waiting` events); decision 0171.
- **Acceptance:**
  - `fs_flow_67_open_waits_are_listed`: *Given* E04 waiting on its scenario confirmation and E07 parked, *when* the workspace state is read, *then* both flows are listed with their waits, E07 as parked.

#### FS-FLOW-68 The inbox

`inbox.list` is a read that lists every open question of the project from every source (FS-FLOW-12) and every flow, open or parked, grouped by subject (a brief, an IR file, a unit, a flow), each with its flow, source, words, options, proposed answer, evidence when a judge asks, and its **age** since it was asked. It never answers, parks, delegates or expires a question.

- **Source:** plan §7.6 (`inbox.list`: questions from every source, grouped by subject); Q-PRIN-1 (decided: show the age, never park or answer automatically); old docs `docs/sherpa.md` §2.10.
- **Acceptance:**
  - `fs_flow_68_inbox_groups_by_subject`: *Given* two flows with questions on `lend.loans` and one on Lend's brief, *when* `inbox.list` runs with a standing clock ten days after the first was asked, *then* the questions are in two groups, each with its age, and the tree is unchanged.

#### FS-FLOW-69 Notification of waiting questions

`inbox.notify` is a write that runs the person's notify command from their settings folder (never from a project file, [13-targets-release.md](13-targets-release.md)) once for each question born since the last notification, and once more for each question open past the person's `notify.afterDays` (3 when unset), passing in its environment the event (`born` or `waiting`), the subject, the question's ID and its words. What was notified is kept in the settings folder, so each notification happens once per person and machine. A person with no notify command set is notified of nothing, and the write exits 0.

- **Source:** Q-PRIN-1 (decided: notify once when past a configured number of days); old docs `docs/sherpa.md` §2.10 (`inbox notify`, `notify.command`, the variables).
- **Acceptance:**
  - `fs_flow_69_notifies_once_past_the_days`: *Given* a notify command that records its calls and one question open for four days, *when* `inbox.notify` runs twice, *then* the command ran once with event `waiting` and the question's ID.

#### FS-FLOW-70 Cost and people counts of a flow

`flow.cost {id}` is a read returning the flow's model cost (uncached calls at the configuration's prices, staged copies included, notional on a subscription), its machine minutes, and its people counts: **decisions** (green lights, and `park`, `close`, `continue` decisions) and **interactions** (every answer, confirmation, ready, accept, amendment and intent), with **human minutes** estimated from the interval between what was shown and the act, each interval counted at most 15 minutes. These come from the run log and the flow record ([FS-MODEL-38](11-models.md)); no count is a limit, and none enters a prompt or a gate.

- **Source:** old docs `docs/sherpa.md` §6.7 (the three numbers); S1-16 (staged copies counted); [FS-MODEL-38](11-models.md), [FS-MODEL-41](11-models.md).
- **Acceptance:**
  - `fs_flow_70_counts_of_e01`: *Given* E01 run to `done`, *when* `flow.cost` is read, *then* decisions is 1, interactions equals the number of acts other than the green light in the record, and the cost is the sum of E01's uncached calls.

### Each flow kind end to end on Lend

These rules fix the sequence of phases and acts each kind takes on the reference app, so that the Rust engine is validated flow by flow. Each runs on the authored recording and tool recordings, through the CLI and again through JSON-RPC; their scripts are in [16-reference-app.md](16-reference-app.md).

#### FS-FLOW-71 Creation (E01, E02)

A creation flow on Lend's request takes: functional interview turns; `flow.review functional`; `flow.ready functional` (`then: propose` in E01, `interview` in E02); in E01 the proposals step, a refused `flow.accept` without the high-risk IDs, then an accept naming P-1 to P-4; in E02 the architecture interview, `flow.propose`, an accept, and the planted amendment followed by a new ready; `flow.ready architecture`; pre-flight clarification and its answers; merge; harmonise and its answer; a clean harmonise; writing the eight files, kind by kind; scenarios of the two features; Verify; G2's one judge question; the staged packet; one green light; the apply; `done`. The project then holds the eight files frozen at 0.1.0, both generated trees, one approval record and one G3 verdict per file and target.

- **Source:** plan §4.4 (E01, E02); [16-reference-app.md](16-reference-app.md) (FS-APP-14, FS-APP-15, FS-APP-23, FS-APP-28, FS-APP-32).
- **Acceptance:**
  - `fs_flow_71_e01_end_to_end`: *Given* an empty Lend project, the script, the authored recording and the tool recordings, *when* E01 is driven only by `flow.status`, `flow.next` and the acts its waits name, *then* the acts are exactly those listed, in that order, and the end state is as stated.
  - `fs_flow_71_e02_end_to_end`: *Given* the same inputs with E02's script, *when* E02 is driven the same way, *then* its acts are those listed for E02 and its brief carries the amended R-6.

#### FS-FLOW-72 New feature (E03)

A `feature` flow on Lend's brief takes a functional interview on a new link, a ready with `then: unchanged`, the writer's ask for a new port and its answer, a harmonise question about a conflict and its answer, new files and new minor versions written beside the frozen ones, Verify, the packet, one green light, the apply.

- **Source:** plan §4.4 (E03); decision 0172; CR-1 §3 (CR-1.9).
- **Acceptance:**
  - `fs_flow_72_e03_end_to_end`: *Given* Lend after E01, *when* E03 runs to `done`, *then* the new files are at 0.1.0, every edited file is at its next minor version, every earlier frozen copy is unchanged, and one approval record names them.

#### FS-FLOW-73 Intent on a frozen feature (E04)

An `intent` flow takes: the intent; scenarios; the confirmation; the reviser; Verify; the packet; one green light; the apply. It opens `lend.loans` 0.2.0 and freezes it.

- **Source:** plan §4.4 (E04); old docs `docs/sherpa.md` §6.3.
- **Acceptance:**
  - `fs_flow_73_e04_end_to_end`: *Given* Lend after E01, *when* E04 runs to `done`, *then* `lend.loans` 0.2.0 is frozen with the confirmed scenarios locked, both targets' loans units changed, and the flow counted one decision.

#### FS-FLOW-74 Rename (E05)

A `refactor` flow takes: the preview (a read), the start, the rename step, Verify, the packet, one green light, the apply, with no model call at any point.

- **Source:** plan §4.4 (E05); decision 0181.
- **Acceptance:**
  - `fs_flow_74_e05_end_to_end`: *Given* Lend after E01 and a provider that refuses every call, *when* E05 runs to `done`, *then* no call was made and the renamed IDs appear in every generated tree.

#### FS-FLOW-75 Code flow to a backport across platforms (E06)

A `code` flow on an iOS edit takes: the token rung (refused); the reader's questions and answers; a neutral intent; the checks (the frozen specification holds); the cross-platform question answered `accept`; the backport of the proposal (draft, reviser, checks); Verify; the packet with the edited file's fate `start`; one green light; the apply, which regenerates Android.

- **Source:** plan §4.4 (E06); decisions 0189, 0062.
- **Acceptance:**
  - `fs_flow_75_e06_end_to_end`: *Given* Lend after E01 with E06's iOS edit on disk, *when* E06 runs to `done`, *then* `lend.loans` has a new minor version, the Android loans unit changed, and the iOS file was written by the implementer starting from the person's bytes.

#### FS-FLOW-76 Platform-only, through the exception packet, park and resume (E07)

A `code` flow on an Android edit touching model units of both features goes to the exception packet at start; it is parked, resumed, and decided `continue`; the neutral route's cross-platform step finds a vocabulary gap answered `keep`; the rung question is answered `unit` with reason `platform-quirk` for each file; the packet keeps the files; one green light; the apply generates nothing on iOS and records the person units.

- **Source:** plan §4.4 (E07); decisions 0189, S1-06, S1-14.
- **Acceptance:**
  - `fs_flow_76_e07_end_to_end`: *Given* Lend after E01 with E07's Android edit on disk, *when* E07 runs to `done`, *then* the iOS tree is byte-identical to before, each Android file is a person unit with reason `platform-quirk`, and `.sherpa/followups/<flow>.yaml` names the extension.

#### FS-FLOW-77 Exactly one approval per attempt, on every path

For every flow of FS-FLOW-71 to FS-FLOW-76, E08 and E09, the number of approval records naming the flow equals its number of attempts that reached a green light, and each names its attempt's packet. No confirmation, answer, ready, accept, proposal group, decision or adoption writes an approval record.

- **Source:** principle FS-PRIN-08; decision 0183; CR-1 §3 ("the one-record test is extended to every new path"); plan §4.2.
- **Acceptance:**
  - `fs_flow_77_one_approval_per_attempt_everywhere`: *Given* the end of each of E01 to E09, *when* `.sherpa/approvals/` is read, *then* each flow has one record per attempt (two for E08, one for every other), and every other act is in a flow record or a log, never in `.sherpa/approvals/`.

## Deliberate differences

- **One flow record per flow with a UUID ID** (`CH-<uuid>`) instead of `CH-n`, and the phase and step are never stored. Reason: [01-records.md](01-records.md) FS-REC-10; plan §3.11 (status is a pure function).
- **No `drafts` entry** (the old `flow create --irs`): a draft exists only inside a flow (FS-FLOW-05), and `check` reports an orphan draft. Reason: FS-PRIN-02, Q-PRIN-2.
- **Two new entries: `asset` and `unit`.** A changed asset becomes a patch version through a flow; an escalation outside a flow is settled by a code flow on that unit. Reason: [FS-IR-80](02-ir.md) and FS-REC-03 (the asset is the person's file); Q-GEN-1 (settled by starting a flow); FS-PRIN-08 (the release and a G0 acceptance are the only acts outside flows).
- **The token route no longer writes the tokens file.** It names the asset values for the person to change, then continues as an asset flow. Reason: the tokens file is a human file the engine never rewrites (FS-REC-03, FS-APP-02). See Q-FLOW-1.
- **No `hand.*` acts.** Adoption (`seed`, `unit`) is a fate inside a code flow under its green light; `hand.declare` is a code flow started in place (its files are held); `hand.decide` is a `personCode` question; `hand.cap` is a `cap` question. Only `hand.list` remains, as a read. Reason: FS-PRIN-08 (one approval per attempt, the release the only act outside flows); 0187; Q-GEN-1; Q-GEN-7.
- **No limit of two `keep` decisions on a person unit.** Inside a flow `keep` changes the specification so the code holds, so nothing diverges. Reason: 0187 (keep is a spec change); FS-PRIN-12.
- **No exception packet for a number of rounds or questions** (old `limits.changeRounds` 3, `limits.changeQuestions` 8). Only structural reasons and spent model-only bounds raise it. Reason: FS-PRIN-12, CR-1 OQ-3.
- **No budget pause** (`budgets.change`, exit 3 with `waiting`). Reason: FS-MODEL-41.
- **No expiry, delegation or parking by time** of a question (`limits.questionDays`, `limits.changeWaitDays`, `inbox.reopen`): the inbox shows age, and notification happens once past `notify.afterDays`. Reason: FS-PRIN-07, Q-PRIN-1.
- **Park and close at any wait for a person,** not only at the exception packet; `freeze` at the exception packet is renamed `continue`, since nothing freezes before the green light. Reason: plan §3.11 ("`close` reverts the drafts and `park` is a resumable state"); clarity. See Q-FLOW-6.
- **Closing a creation flow removes its never-frozen drafts** and their operation logs; the brief and links stay. Reason: no draft outside a flow (FS-FLOW-05). See Q-FLOW-2.
- **The green light act only records; the apply is the next machine step.** The old act applied in the same call. Reason: an act is one short write, resumable on its own (FS-FLOW-66); the apply is cancellable and resumable as a step.
- **G4 runs in the staging copy before the apply,** and the flow is `done` when the apply completes; the old engine applied, then ran G4 in a `ready` step. Reason: nothing is applied unless G4 passes; one less phase.
- **The apply reuses the attempt's one staging copy and runs the tool layers again in it,** instead of staging twice from scratch. Reason: S6-03 (stage once, build caches linked); what is applied is proved on the bytes applied. See Q-FLOW-3.
- **The green light names code hashes per IR and target** as well as IR versions, and a mismatch at the apply is `approval/mismatch`. Reason: owner (2026-12-16).
- **A judge's "change" on another IR file adds that file to the flow** at its next minor version, instead of blocking until the reviser's bound. Reason: S2 report §8 (not routed). See Q-FLOW-5.
- **A major version is opened only on a person's `yes`** to a `version` question; the old engine needed `ir bump` by hand. Reason: Q-PRIN-2 (no bump outside a flow); FS-PRIN-07.
- **Proposed scenarios are answered as one act per file** (`flow.acceptScenarios`), with equivalence declarations in the same act; the person may take the whole group or part of it, and what is not taken stays proposed. Reason: FS-SEM-56 (owner, 2026-12-16); FS-PRIN-07 (nothing dropped by default).
- **The edit-changed confirmation is a question** (`by: edit`) instead of `flow.next {confirm: true}`. Reason: an act is never a flag on a machine step.
- **Divergences and the exception choice are answered with `flow.answer` and `flow.decide`;** `flow.resolve` is gone. Reason: one answering act for every flow question (FS-FLOW-13).
- **Branch names are `flow/<id>`** instead of `change/CH-n`. Reason: the Change is not a concept a person sees (0170).
- **One server serves worktree flows,** routing by the flow's stub; a second server per worktree is no longer needed. Reason: plan Q12. See Q-FLOW-7.
- **No advanced step methods** (`flow.open`, `flow.read`, `flow.scenarios`, `flow.revise`, `flow.check`, `flow.verify`, `flow.greenLightPacket`, `flow.ready` as G4): the client drives only with `flow.next` and the acts; `flow.packetText` stays as a read. Reason: plan §7.6 (machine steps: `flow.next`); `flow.ready` now names CR-1's act.
- **A flow whose apply is done is never behind.** The old engine could put a flow behind between its Result and G4. Reason: G4 belongs to the attempt; nothing of the flow runs after its apply.

## Decided questions

The owner accepted every recommendation below on 2026-12-17 (SP-C review); each is now part of the rules above.

- **Q-FLOW-1 The token route and the tokens asset.** The tokens file is a person's asset (FS-REC-03, FS-APP-02), so the engine cannot write the values a person's token edit implies. Options: (a) the flow names the exact values and waits for the person to change the asset, then continues as an asset flow; (b) make the tokens asset an engine-owned record written at the green light. **Recommendation:** (a), as FS-FLOW-41 says: no exception to "human files are never rewritten", and the person sees the values before they change. Blocks FS-FLOW-41. **Decided (2026-12-17):** as recommended.
- **Q-FLOW-2 Closing a creation flow.** Remove the drafts that were never frozen, with their operation logs (history stays in git and in the closed flow record), or keep them as drafts no flow holds? **Recommendation:** remove them (FS-FLOW-55); a held-by-nobody draft would contradict FS-FLOW-05 and could never be frozen. The brief and its links stay, since they are what people said. Blocks FS-FLOW-55. **Decided (2026-12-17):** as recommended.
- **Q-FLOW-3 What the apply runs.** After the green light, reuse the staging copy and (a) run the tool layers of G3 and G4 again on it, or (b) trust the results computed when the packet was staged and only move files. **Recommendation:** (a): incremental builds on the same copy are cheap with linked caches, a flaky tool or a changed machine is caught before anything is applied, and it is what gives "a failure after the green light" (T1, 0187) its meaning. Blocks FS-FLOW-32, FS-FLOW-34. **Decided (2026-12-17):** as recommended.
- **Q-FLOW-4 Adoption only inside code flows.** Drop `hand.adopt`, `hand.declare`, `hand.decide` and `hand.cap` as acts, making adoption a fate under a code flow's green light and the others flow questions? **Recommendation:** yes (FS-FLOW-50 to FS-FLOW-52): FS-PRIN-08 says the release is the one act outside flows, and an adoption writes the generated tree's lock, which only an apply may write. Blocks FS-FLOW-50, FS-FLOW-51, FS-FLOW-52. **Decided (2026-12-17):** as recommended.
- **Q-FLOW-5 A judge's "change" on another file.** Add that file to the flow at its next minor version (FS-FLOW-23), or keep the old behaviour (Verify blocks, the flow waits past the reviser's bound)? **Recommendation:** add it: the person asked for the change and the flow can make it; the only cost is a wider packet. When another flow holds the file, the flow waits naming it. Blocks FS-FLOW-23. **Decided (2026-12-17):** as recommended.
- **Q-FLOW-6 Park and close.** At any wait for a person, or only at the exception packet as before? **Recommendation:** at any wait (FS-FLOW-53, FS-FLOW-55): a person must be able to set aside or abandon a creation or an intent too, and a paused flow is the only alternative to an open draft forever. Blocks FS-FLOW-53, FS-FLOW-55. **Decided (2026-12-17):** as recommended.
- **Q-FLOW-7 Worktree flows (plan Q12).** One server serving a flow in a worktree, or a second server per worktree? **Recommendation:** one server, routing every flow method by the flow's ID through the main tree's stub, with an optional `flow` parameter on other methods and the worktree's own lock (FS-FLOW-62): the protocol is new, the IDE needs one connection, and a server never serves a folder its project's stubs do not name. Blocks FS-FLOW-62. **Decided (2026-12-17):** as recommended. Plan §9 Q12 is marked decided.
