# 00 Principles (`PRIN`)

## Purpose

These are the invariants that hold in every area of sherpa. Each is short and testable at engine level; the area files hold the detailed rules and name the principle they serve. A rule in another file that contradicts a principle is wrong, and the principle wins until the owner says otherwise.

## Concepts

- **Project, person, engine, model, tool, act:** as in [README.md](README.md) §Words.
- **IR:** the versioned YAML specification of the app, in IR files ([02-ir.md](02-ir.md)).
- **Record:** a file the engine writes under the project to remember something (a flow, a finding, an approval, a verdict, a log). The map of every record is in [01-records.md](01-records.md).
- **Committed record:** a record meant to be reviewed in git (P-C). **Machine file:** a record of one machine only (caches, run logs, the lock, staging), ignored by git. Defined in [01-records.md](01-records.md).
- **Flow:** one run of the spec→code or code→spec→code workflow, kept in one flow record ([08-flows.md](08-flows.md)). An **attempt** is the part of a flow that ends in one green light.
- **Packet:** what the engine shows a person before an act, with its hash ([07-gates.md](07-gates.md)).
- **Green light:** the one approval a person gives per attempt, at the boundary between the specification and the code.
- **Question:** anything the engine needs a person to decide, open until a person answers it.
- **Read / write:** a read is a method or command declared as changing nothing; every other method or command is a write ([14-protocol.md](14-protocol.md)).
- **Step:** one unit of machine work of a flow that `flow next` runs ([08-flows.md](08-flows.md)).
- **Pack:** the data that holds everything the engine knows about one platform ([10-packs.md](10-packs.md)).
- **Inputs of a result:** every committed record, IR file, pack and setting that a computation reads.

## Rules

### The IR and the code

#### FS-PRIN-01 The IR is the source of truth

The IR is the specification of the app. Generated code, tests, views, diagrams and stored oracles are derived from the IR, the packs and committed records only. Where derived output and the IR disagree, the derived output is wrong: the engine reports it (drift, stale oracle, stale view) and never changes the IR to match it, except through a flow a person started (code→spec→code).

- **Source:** old docs `docs/sherpa.md` §1.1; `CLAUDE.md` (Invariants); plan §0 decision 6.
- **Acceptance:**
  - `fs_prin_01_derived_output_never_changes_the_ir`: *Given* a frozen project whose generated file was edited by hand, *when* every read and every write that is not a flow is run (`check`, `drift`, `generate`, `replay`), *then* no IR file and no operation log changes.

#### FS-PRIN-02 Only the engine writes the IR; no person edits it

Every change to an IR file is made by the engine as a step of a flow (a model writer or reviser, a scenario writer, a refactoring, a backport) and recorded as an operation. No method or command lets a person, or a client, set the content of an IR element directly. A draft whose bytes are not the end of its recorded chain is invalid (`ir/hand-edited`). A frozen IR file never changes; a new version is a new draft. Details: [06-ir-writing.md](06-ir-writing.md), [02-ir.md](02-ir.md).

- **Source:** owner decision T9; decisions 0047, 0181; old docs `docs/sherpa.md` §1.1.
- **Acceptance:**
  - `fs_prin_02_no_method_edits_an_ir_element`: *Given* the protocol's method table, *when* every method is listed, *then* none takes an IR element's content as a parameter to write it.
  - `fs_prin_02_hand_edited_draft_is_invalid`: *Given* a draft written by the engine, *when* one byte of it is changed outside the engine and the project is checked, *then* the file reports `ir/hand-edited`.
  - `fs_prin_02_frozen_file_never_changes`: *Given* a frozen IR file, *when* a flow on it runs to `done`, *then* the frozen file's bytes are unchanged and the change lives in a new version.

#### FS-PRIN-03 Only the engine writes project records

A client (the CLI, the IDE, a script through JSON-RPC) never writes a file of the project; it asks the engine through a method. The engine writes every record of [01-records.md](01-records.md) except the files people own (`.sherpa/config.yaml`, team rules, project profiles, `native/`), which the engine reads and never rewrites.

- **Source:** old docs `docs/sherpa.md` §1.1 (client contract); plan §3.6 and Q7.
- **Acceptance:**
  - `fs_prin_03_engine_never_rewrites_human_files`: *Given* a project whose `.sherpa/config.yaml`, team rules and `native/` tree have known bytes, *when* a flow runs to `done` and every setting the engine can set is set, *then* those files keep their bytes.

#### FS-PRIN-04 Generated code is never edited by hand

Every file under `generated/<target>/` is written by the engine and listed in that target's generation lock with the hash of its inputs and content. A byte changed outside the engine is **drift**: the engine reports it, G4 does not pass on it, and the only ways it is kept are a code→spec→code flow or code people own under `native/`. Details: [09-generation.md](09-generation.md).

- **Source:** old docs `docs/sherpa.md` §1.1, §2.6–2.7; `CLAUDE.md` (Invariants).
- **Acceptance:**
  - `fs_prin_04_hand_edit_is_drift`: *Given* a generated project with no drift, *when* one generated file is edited and `drift` runs, *then* that file is reported as drift with exit 1.
  - `fs_prin_04_drift_blocks_g4`: *Given* the same edit, *when* G4 runs on the composition, *then* G4 does not pass and names the file.

### Determinism

#### FS-PRIN-05 Unchanged inputs: zero model calls and zero diff

A command run on inputs that have not changed since the engine last produced its output calls no model and changes no committed byte. Two runs of the same command on equal copies of a project, with the same clock and seed, write equal bytes. Model calls are keyed by the hash of what they are asked ([11-models.md](11-models.md)), and nothing the engine sends a model depends on the time, the machine, or the order of a hash map.

- **Source:** old docs `docs/sherpa.md` §1.2 (D1, D3); `CLAUDE.md` (Determinism); plan §4.2.
- **Acceptance:**
  - `fs_prin_05_rerun_makes_no_call_and_no_diff`: *Given* a project that ran a flow to `done`, *when* `generate` runs again on every target with a provider that refuses every call, *then* it exits 0, no call is made and `git status` is clean.
  - `fs_prin_05_equal_copies_write_equal_bytes`: *Given* two equal copies, the same `--now` and the same `SHERPA_SEED`, *when* the same commands run on each, *then* the two trees are byte-identical.

#### FS-PRIN-06 Replay on a clean clone

A fresh clone of a project, with no machine file at all (no cache, no run log), replays: the engine computes that generation would write, remove and call nothing on every target, that no draft differs from the end of its chain, and every gate result it reports is the one the original machine reported. Gate inputs come only from committed records ([01-records.md](01-records.md) FS-REC-18).

- **Source:** old docs `docs/sherpa.md` §1.2 (D1 replay, CI on a second clone); S5-05; plan §3.10.
- **Acceptance:**
  - `fs_prin_06_clean_clone_replays`: *Given* the reference app committed after a flow to `done`, *when* it is cloned into an empty folder and `replay` runs with a provider that refuses every call, *then* it exits 0 with zero calls and zero diff.
  - `fs_prin_06_gate_results_equal_on_clone`: *Given* the same clone, *when* G2 and G4 are computed on it, *then* their layer results equal those recorded on the machine that ran the flow.

### People

#### FS-PRIN-07 No default is taken for a person

Whatever the engine would have to guess, decide on a person's behalf, or leave doubtful becomes a question for a person, and the work that depends on it waits (exit 3) until a person answers. A question is never answered by elapsed time, by a model, by a policy, or by a count of how many models raised it. A proposed answer may be shown as the default of a question; it counts only when a person gives it as their answer.

- **Source:** decisions 0160, 0161, 0184, 0188; CR-1 §3 ("No default is taken for a person"); old docs `docs/sherpa.md` §1.4.
- **Acceptance:**
  - `fs_prin_07_open_question_waits`: *Given* a flow with one open question whose proposed answer is "keep", *when* `flow next` runs, *then* it exits 3 with the question in `waiting` and nothing after it runs.
  - `fs_prin_07_time_never_answers`: *Given* the same flow, *when* the clock is moved one year ahead and `flow next` runs, *then* the question is still open and the exit is 3.
  - `fs_prin_07_proposed_answer_needs_the_act`: *Given* the same question, *when* the person answers with the proposed option, *then* the answer is recorded with the person's identity as theirs.

#### FS-PRIN-08 One green light per attempt

A flow asks a person for exactly one approval per attempt: the green light, bound to the packet of the specification it authorizes. Everything else a person says during a flow (answers, confirmations, proposals accepted, decisions on findings) is a recorded answer, not an approval. After the green light only programs run; a program's failure returns the flow to iteration with a question, and the next attempt needs a new green light. Two acts are outside flows: the release approval (G5), and the acceptance of a G0 baseline, an act on the engine's configuration that is kept in the baseline record, not in `.sherpa/approvals/`. Details: [08-flows.md](08-flows.md), [12-eval.md](12-eval.md), [13-targets-release.md](13-targets-release.md).

- **Source:** P-A, OD-3, OD-7, T1; decisions 0183, 0187; Q-EVAL-1 of [12-eval.md](12-eval.md) (the G0 acceptance named as the second act outside flows, SP-C, 2026-12-17).
- **Acceptance:**
  - `fs_prin_08_one_approval_record_per_attempt`: *Given* a spec flow run to `done` with one attempt, *when* the approvals are listed, *then* exactly one approval record exists for the flow.
  - `fs_prin_08_failure_needs_a_new_green_light`: *Given* a flow whose build fails after its green light, *when* the person answers the failure's question and the flow reaches its packet again, *then* the flow waits for a second green light and the first one authorizes nothing more.

#### FS-PRIN-09 An act is bound to the hash of what was shown

Every act of a person carries the hash of the packet the person was shown, and the engine recomputes that packet before recording the act. An act on a packet that changed is refused (`packet/stale`, exit 5); an act on a packet never shown is refused (`packet/unseen`, exit 5). An approval counts only while what it names has the hashes it names.

- **Source:** decisions 0183, 0186; S1-07, S1-12; old docs `docs/sherpa.md` §1.3.
- **Acceptance:**
  - `fs_prin_09_stale_packet_is_refused`: *Given* a green-light packet shown with hash H, *when* a draft changes and the green light is given with H, *then* it is refused with `packet/stale`, exit 5, and nothing is recorded.
  - `fs_prin_09_unseen_packet_is_refused`: *Given* a flow, *when* a green light is given with a hash no packet of the flow had, *then* it is refused with `packet/unseen`, exit 5.

#### FS-PRIN-10 No roles

People have no roles. Any person with access to the project may give any act; the engine never checks who a person is against a role, and git review judges who did what. The roles that exist are the models' roles ([11-models.md](11-models.md)).

- **Source:** P-C, OD-6; decision 0178.
- **Acceptance:**
  - `fs_prin_10_any_person_may_act`: *Given* a project with two git identities, *when* the first answers the questions of a flow and the second gives its green light, *then* both acts are recorded and the flow goes on.

#### FS-PRIN-11 Signing is optional per project

A project says whether it signs acts: `none` (when it says nothing) or `ssh`. With `none`, an act is a record of who gave it (the git identity of the machine), when, and the packet hash; with no git identity the act is refused (`act/no-author`, exit 5). With `ssh`, every act is signed with the key the person names or the key in their settings, never a key taken by default, and refused without one (`signing/no-key`, exit 5). A key is always a path on the engine's machine; key material never crosses the protocol. Details: [13-targets-release.md](13-targets-release.md).

- **Source:** P-D, OD-10; decision 0179.
- **Acceptance:**
  - `fs_prin_11_unsigned_project_needs_no_key`: *Given* a project with no signing setting and a git identity, *when* a flow runs to `done`, *then* every act records that identity and no key is read.
  - `fs_prin_11_no_identity_is_refused`: *Given* the same project with no git identity, *when* an act is given, *then* it is refused with `act/no-author`, exit 5.
  - `fs_prin_11_ssh_without_key_is_refused`: *Given* a project with `signing: ssh` and no key given or set, *when* an act is given, *then* it is refused with `signing/no-key`, exit 5, even if `~/.ssh/id_ed25519` exists.

#### FS-PRIN-12 No cap on questions or cost; a meter exists

No limit of any kind applies to the number of questions, interview turns, phases, clarifications, harmonisation passes, money or tokens. Model-only repair loops keep their bounds, and each bound ends in a question for a person, never in a stop. The engine keeps a cost meter (calls, tokens, cost at configured prices, marked notional on a subscription) that clients can read; the meter never enters a prompt.

- **Source:** CR-1 OQ-3 and §3 (CR-1.2); OD-11 as amended; S5-07; plan §3.11.
- **Acceptance:**
  - `fs_prin_12_no_budget_key_exists`: *Given* a project config with a `budgets` key, *when* the project is loaded, *then* the key is refused as unknown.
  - `fs_prin_12_meter_never_in_prompt`: *Given* a flow that spent a known cost, *when* the next model call is assembled, *then* no figure of the meter appears in it, and `flow.status` reports the cost.
  - `fs_prin_12_repair_bound_ends_in_a_question`: *Given* a reviser that fails Verify on every attempt, *when* its bound is reached, *then* the flow waits for a person (exit 3), and does not fail.

### Robustness

#### FS-PRIN-13 Reads write nothing

A read changes no byte under the project and under the person's settings folder, takes no lock, and never waits for a writer. It answers from what is on disk, even while a write runs. Facts that only a write can record (a flow that fell behind its base, a pending apply) are reported by the read and recorded by the next write.

- **Source:** OD-5; S1-03; S0-16; plan §4.2.
- **Acceptance:**
  - `fs_prin_13_every_read_leaves_the_tree_identical`: *Given* a project in the middle of a flow, *when* every read method of the protocol runs with valid parameters, *then* a snapshot of the project and settings folder before and after is identical.
  - `fs_prin_13_read_answers_during_a_write`: *Given* a writer holding the lock, *when* a read runs, *then* it answers with exit 0 and does not wait.

#### FS-PRIN-14 Every step resumes after a crash

A process killed at any point (a model call, a tool run, a file write) leaves a project from which the next `flow next`, or the same act given again, reaches the end an uninterrupted run reaches, with the same committed records (times and durations aside). A model call answered before the stop is answered from the cache, not paid again; an act cut part way is finished, never recorded twice. Details: [01-records.md](01-records.md) (atomic writes, logs, the apply journal), [08-flows.md](08-flows.md) (steps), [11-models.md](11-models.md) (the cache).

- **Source:** P-B; decisions 0180, 0182; plan §3.10, §4.3.
- **Acceptance:**
  - `fs_prin_14_kill_at_every_failpoint_reaches_the_same_end`: *Given* the reference app's creation flow and its uninterrupted end, *when* the run is killed at each failpoint in turn and resumed, *then* each end equals the reference end and the call log counts no call twice.
  - `fs_prin_14_real_sigkill_resumes`: *Given* a child `sherpa flow next` process, *when* it is killed with SIGKILL during a step, *then* the next `flow next` takes the lock and ends where the unkilled run ends.

#### FS-PRIN-15 One writer at a time

At most one write runs on a project at a time, across every process on the machine. A second writer does not wait: it stops with exit 4 and names the holder. Details: [01-records.md](01-records.md) FS-REC-16.

- **Source:** S1-04; decision 0180; plan §1.3, §3.10.
- **Acceptance:**
  - `fs_prin_15_second_writer_gets_exit_4`: *Given* one process holding a write on a project, *when* a second process starts a write, *then* the second exits 4 naming the first, and the project shows only the first's changes.

### Boundaries

#### FS-PRIN-16 Secrets and machine values never enter the repository

A secret is never a value in a project file, a record, a log, a prompt, a protocol message or a tool's argument list: the project holds only a reference to it (`keychain:`, `env:`, `file:`), resolved when a tool runs and passed in its environment only. Values of one machine or one person (paths, devices, SDKs, keys, trusted roots, notification commands) live under the person's settings folder (`~/.config/sherpa/`, or `$SHERPA_HOME`), never in the project. A value of the wrong scope in a project file is refused (`settings/out-of-scope`). Details: [13-targets-release.md](13-targets-release.md).

- **Source:** old docs `docs/sherpa.md` §1.6, §8.1–8.2; S0-10; `CLAUDE.md` (Invariants).
- **Acceptance:**
  - `fs_prin_16_secret_value_never_written`: *Given* a secret reference whose value is a known string, *when* a release check runs a tool that needs it, *then* the string appears in the tool's environment only, and in no file under the project, no run log and no event.
  - `fs_prin_16_machine_value_in_project_is_refused`: *Given* a simulator name in `.sherpa/config.yaml`, *when* the project is loaded, *then* it reports `settings/out-of-scope`.

#### FS-PRIN-17 Packs hold all platform knowledge

Everything specific to a platform (languages, frameworks, build tools, file layouts, templates, how a tool's output is read) is in a pack. The engine's code and texts name no platform, language or platform tool, and adding a platform needs a pack, not an engine change. Details: [10-packs.md](10-packs.md).

- **Source:** old docs `docs/sherpa.md` §1.1; `CLAUDE.md` (Architecture); plan §3.5, §3.9.
- **Acceptance:**
  - `fs_prin_17_engine_names_no_platform`: *Given* the engine's source and message catalogue, *when* they are searched for the words of the platform list kept by the test (Swift, Kotlin, Xcode, Gradle, SwiftUI, Compose, iOS, Android, …), *then* there is no hit outside test fixtures.

#### FS-PRIN-18 One library, two fronts, one set of exit codes

Every use case is reachable from the CLI and from JSON-RPC with the same parameters, the same result and the same exit. The exits are: **0** done or passed; **1** failed; **2** usage (a wrong command, parameter or value); **3** waits for a person; **4** paused, locked or cancelled (it can be run again as it is); **5** refused (a rule of the engine stops it). Over JSON-RPC every error carries the same number in `data.exit`. Details: [14-protocol.md](14-protocol.md).

- **Source:** old docs `docs/sherpa.md` §9.6; `CLAUDE.md` (Exit codes); plan §3.3.
- **Acceptance:**
  - `fs_prin_18_cli_and_rpc_exits_agree`: *Given* one scenario per exit code (a pass, a failed check, an unknown flag, an open question, a held lock, a stale packet), *when* each runs through the CLI and through JSON-RPC, *then* the CLI's exit equals `data.exit` (or 0 for a result) in every case.

#### FS-PRIN-19 Tests never call a real model

Under a scripted or recorded provider the engine starts no real provider process and opens no network connection to a model. A call that the recording does not answer fails (`model/unrecorded`, exit 1); it never falls back to a real model. Platform tools are answered the same way from a tool recording. Starting anything that calls a real model needs the owner's go-ahead and is never part of the test suite.

- **Source:** `CLAUDE.md` ("Tests never call a real model"); decision 0190 (tool recordings, observed behaviour of `SHERPA_TOOLS`: a program with no answer gets exit 127, nothing real runs); plan §4.1.
- **Acceptance:**
  - `fs_prin_19_unrecorded_call_fails`: *Given* `SHERPA_RECORDING` naming an empty recording and a `claude` binary on `PATH` that records being started, *when* a flow step needs a model, *then* the command exits 1 with `model/unrecorded` and the binary was never started.
  - `fs_prin_19_unrecorded_tool_never_runs`: *Given* a tool recording with no answer for a build, *when* G3 runs, *then* no real build tool starts and the layer reports the tool as not answered.

#### FS-PRIN-20 Generated apps hold nothing of the engine

Sherpa is a development engine. What it writes under `generated/<target>/` is the app's own code: it builds, tests and runs with sherpa absent, and holds no reference to it. No package, module, type, function, file or folder name, comment, test output marker or build setting of the generated tree contains the word `sherpa` in any case, and no generated file reads from or writes to the engine's folder `.sherpa/`. What the engine needs to recognise its files (the header line, trace marks, the stub marker, the lines tests print) uses neutral words the pack declares, and its own records of the tree (the lock) live in `.sherpa/`. The generated tests carry their stored oracles as test resources. The same holds for every future target kind.

- **Source:** the owner (2026-12-17: "the produced and deployed apps … must be totally self-consistent and must not hold any reference to sherpa").
- **Acceptance:**
  - `fs_prin_20_generated_tree_never_names_the_engine`: *Given* Lend generated for iOS and Android, *when* every path and every file's bytes under `generated/<target>/` are searched case-insensitively for `sherpa`, *then* nothing is found.

## Deliberate differences

- **The generated app is the engine's no longer.** The old engine generated a runtime named after itself (`SherpaRuntime`), `SHERPA-*` test lines, `// sherpa:` headers and marks, a lock inside the generated tree, and an Android build whose output went to the engine's cache. Reason: FS-PRIN-20.
- **No answer by elapsed time.** The old engine let an expired reviser question on a file a policy could attest take its default as an "assumption" after `limits.questionDays`, and parked a subject after `limits.changeWaitDays` (sherpa.md §2.10). The new engine never answers a question by time (FS-PRIN-07). Reason: 0160 and CR-1 ("no default is taken for a person"); the old exception contradicted both.
- **No budgets.** `budgets.run|ir|gate` (pause, exit 4) and `budgets.change` (exit 3) are gone; a `budgets` key is refused (FS-PRIN-12). Reason: CR-1 OQ-3, S5-07.
- **Exit 4 no longer means "budget reached".** It means paused (a provider unavailable or its limit reached), locked, or cancelled. Reason: no budgets.
- **Unrecorded model call.** The rule that a recorded run never falls back to a real model, and fails with `model/unrecorded`, is now a principle with a test of its own. Reason: the owner's standing rule on real-model runs (`CLAUDE.md`).
- **No sample exemptions.** The old `--now` and recording facilities were refused on `examples/notes`; Notes is dropped (decision 0206), so the refusal is tied to a real provider instead ([01-records.md](01-records.md) FS-REC-21).

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-A review); each is now part of the rules above. Questions that two files asked are answered once: Q-PRIN-2 = Q-IR-6 (a version opens only inside a flow), Q-REC-3 = Q-EXPR-1 (an `int` beyond ±(2⁵³−1) is refused), Q-IR-3 = Q-APP-3 (`modal` is a route kind), Q-IR-2 = Q-SEM-3 (pushed events stay declared and unconsumed in 1.0).

- **Q-PRIN-1** Should a question that waits a long time trigger anything automatic (a reminder through the person's notify command, or listing it as overdue in the inbox)? **Recommendation:** show its age in the inbox and notify once when it is past a configured number of days; never park or answer it automatically. Blocks no rule here; it shapes [08-flows.md](08-flows.md).
- **Q-PRIN-2** May a person still open a new draft version of a frozen IR without a flow (the old `ir bump`, left open in the S1 report)? **Recommendation:** no; a new version is opened only as a step of a flow, so FS-PRIN-02 has no exception. Affects [06-ir-writing.md](06-ir-writing.md) and [08-flows.md](08-flows.md).
