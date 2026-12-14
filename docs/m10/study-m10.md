# M10: study before code

2026-12-12 · stream C of `docs/parallel.md`, branch `s/m10-pilot` from `m7` (410c0fe). Plan: `docs/review/3-piano-rivisto.md` §M10, §6.4; brief `docs/review/6-spec-brief.md` (M10); the owner's answers `docs/m5/answers.md` §3, §5, §6, §7; `docs/review/4-decisioni.md` §4.1 (history with `availableFrom`, no variance on contracts).

This stream **builds** M10. It does not run flow 1 with real models: the integrator does that after E0, one run at a time (§5 is the plan of that run). No real model call, no Xcode or Gradle build, no simulator here.

[V] what I verified in the code; [P] what I propose.

## 1. Where each part of M10 touches the code

### 1.1 The interview with options, defaults and a read-back

- [V] One turn of the interviewer is `{done, question}` (`src/core/spec/interview.ts:9`, `TURN_SCHEMA`); the transcript keeps `{n, by, text}` (`schemas/interview.schema.json`); the loop asks until `done` or `limits.interviewQuestions` (`interview.ts:167-191`). Nothing offers options, nothing proposes a default, nothing reads back what was understood. The CLI and RPC show the open question as text (`src/cli/main.ts:122-136`, `api.ts:271`).
- [P] **Options and a default** in a turn: `options` (up to 4 short answers) and `default` (one of them, or empty), optional in the wire schema so that a turn without them stays valid (the notes recording answers without them, and no answer of the stand-in changes). The engine writes them into the transcript (`options`, `default`: additive fields of the interview schema) and into the turn's text, so CLI, RPC and the brief writer see them without a change. A developer may answer with an option's number or with `default`; the engine records the answer as given and adds `chose: <the option's text>`.
- [P] **Read-back every N answers.** `limits.interviewReadBack` (optional, N ≥ 2): after N developer answers since the last read-back the engine asks the interviewer for a read-back instead of a question (label `interview.readback:<id>:<turn>`, its own output schema): a list of points, each citing the developer turns it rests on. A program refuses a point that cites a turn that is not the developer's, and asks once more with the reason. The read-back becomes an interviewer turn (`kind: readback`, its `points`); the developer confirms or corrects. Absent, there is no read-back (question 2). The limit is read by `interview()` from the config, so `api.ts` does not change.
- [P] `prompts/interviewer.md` says how to offer options and a default, and that a default is a proposal the developer may refuse; `prompts/brief-writer.md` says that an answer "default" or a number is the chosen option, and that what the developer could not answer is an open question with that default, never a fact.

### 1.2 The G0 case `notes-interview-vague` (a case file, not run)

- [V] The eval kinds are `generate`, `verifier`, `probe`, `revise`, `scenario` (`src/core/eval/run.ts:157-272`); an unknown kind throws. The interviewer has no case (plan §6.1: `notes-interview-vague` in M10). The engine's functions reach `run.ts` through `EvalEngine`, built in `evalRun` (`api.ts:556-613`).
- [P] **Kind `interview`.** The case gives a vague request and a scripted developer, by program: to a read-back it says "Yes, that is right."; to a question it gives the next of the case's `answers`, where an entry is a text, `default` ("Take your default.") or `unknown` ("I don't know yet; someone else decides."). Labels computed by program on the transcript and the brief:
  - `options`: the share of questions with at least two options and a default among them;
  - `readBack`: the share of read-backs that cite every developer turn since the one before;
  - `unknownsOpen`: the share of `unknown` answers whose turn, or the question before it, an open question of the brief cites, with a default;
  - `defaultsKept`: the share of `default` answers whose turn a statement or open question of the brief cites.
  Floors in the case: `options` 0.8, `readBack` 1, `unknownsOpen` 1 (question 7). Summary `interviewOptions`, `interviewUnknownsOpen`, with tolerances.
- [P] `EvalEngine.interview` is one new member; `evalRun` gets one line that names a new function of `api.ts` (`interviewCase`). The case file changes G0's `cases` fingerprint: P7 reports every judge as drifted until a new baseline is accepted, as after M7. It is not run here; the integrator runs it with the rest of G0 (§5).

### 1.3 `examples/steps`, the pilot, up to its brief

- [V] The sample `examples/notes` holds `.sherpa/config.yaml`, rules, decisions, the frozen IR, packs, generated code, `native/`, `app/`, and `fixtures/` with the interview and the recorded answers of the stand-in (`test/support/stand-in.ts`, `test/support/notes.ts`).
- [P] `examples/steps/` as far as no model and no signature is needed: `.sherpa/config.yaml` (no machine value: no simulator, no local Gradle path; `interviewReadBack: 4`), `.sherpa/rules/spec.yaml`, `.sherpa/decisions/steps.yaml` (the owner's choices of `answers.md` §6, as notes has them, `source: brief`), `fixtures/interview.yaml` (the developer's side: request and answers, written from `answers.md` §6, to be confirmed by the owner, question 5), and the host apps (§1.5). No brief, no IR, no approval, no generated code, no recording of a model: the brief is written by the interviewer in the integrator's run and approved there.
- [P] The IDs the host apps are written against are fixed by decisions of the log: `steps.domain`, `steps.step-sensor` (the port `StepSensor`), `steps.feature`, `steps.app`. The writer's prompt already names files `<brief>.<part>` (0059 §1).
- [P] **The port.** `StepSensor`, L4, `risk: high` (reasons `l4-port`, `personal-data`); operations `authorization`, `today`, `history(days)`; `history` returns the days it has and `availableFrom`, the first day the platform can answer for (iOS: CoreMotion keeps 7 days; Android: the first sample the module persisted). **No variance on the contract** (4-decisioni §4.1): a day before `availableFrom` is "no data", not zero, on both targets. This is said in the decisions, not written as IR: the IR is the writer's.
- [P] A **test fixture of the pilot's IR** (`test/fixtures/steps/`: domain and port, hand-written as the stand-in's answer, as `test/support/notes.ts` is for notes), so that the negative tests of M6 and M7 that apply to a port, and the new one of §1.4, run on the pilot's port now. It is never copied into `examples/steps/.sherpa/ir/`: the sample's IR comes from the writer.

### 1.4 The port's exception packet signed by its `port-owner`

- [V] G2 on a port may be approved by an owner or by `port-owner:<port>` (`src/core/approvers.ts:138-145`, `rolesFor`; checked at record, `approvals.ts:117`, and at read, `approvals.ts:78-80`). The packet of a port carries the exception reason "a port to code people write (rung L4)" and says who signs: "the owner of the port, or an owner of the project" (`src/core/packets/behavior.ts:271-273`). So today an owner freezes the port without its owner.
- [P] **G2 on a port is approved only by `port-owner:<port>`** (question 1). An owner who writes no port module is not its owner; an owner who is adds the role in a new version of the approvers file. The packet says so. Negative test: the pilot's port approved by an owner who is not its port owner is refused at `gate approve`, and an approval record of such a person written to disk is not an approval (`ir freeze` stays at the human layer); the port owner's approval freezes it.
- [V] The test people (`test/support/signers.ts`) have no port owner; the sample developer freezes `notes.note-store` in many tests. [P] The sample developer gets `port-owner:notes.note-store` and `port-owner:steps.step-sensor`. The sample's own approvals of the port are ratified records from before M6a and are read as before.
- [V] `approvers simulate` gives the simulated owner the `port-owner` role of the ports that exist when it runs (`api.ts:647-668`). In a run from the brief no port exists yet. [P] The run plan (§5) signs a second version of the approvers file after `ir write` (`approvers sign`), with the simulated key; no change to `simulate`.

### 1.5 Host apps and permissions

- [V] Host apps are written by people and outside every gate (0041). Nothing in the engine knows a permission.
- [P] `examples/steps/app/ios` (Xcode project, copied in form from the notes host: one Swift file; `INFOPLIST_KEY_NSMotionUsageDescription` in the build settings) and `examples/steps/app/android` (Gradle application; `ACTIVITY_RECOGNITION` and `RECEIVE_BOOT_COMPLETED` in the manifest; the activity asks for `ACTIVITY_RECOGNITION` at run time on API 29 and later, before it builds the root). They are written against the generated names that follow from the IDs of §1.3 (`StepsAppRoot`, `StepsAppRootView`; `generated.steps.app`) and against the module names of `native/` that the module's author will use (`StepSensor`, `CoreMotionStepSensor`; `stepsensor`, `CounterStepSensor`). They cannot be built before the IR is frozen and generated, and are not built here. The permission state itself reaches the feature through the port (`authorization`: granted, denied, restricted, not determined), so "permission denied" and "restricted" are scenarios of the feature, not code of the host.
- [P] No gate checks the host's permission declarations (0041 stands). A missing `NSMotionUsageDescription` crashes the app at the first CoreMotion call; the device checklist (§5) has a line for it. A program check (a port declaring the keys its targets need, G4 reading the host) is left as a follow-up.

### 1.6 The four findings on the iOS store (`answers.md` §3)

- [V] `examples/notes/.sherpa/findings/G3-notes.note-store@ios.yaml`: four advisory findings of the high-risk review on `native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift`: no bound on the 5-second timeout of the contract and a whole-file read on every save; a cause discarded and an unreadable file that fails the store for ever; `fileExists` false on an unknown state treated as an empty store; no data-protection class.
- [P] Fix all four in the module (people's code: no gate is changed): the notes kept in memory after the first read; each file operation raced against the contract's 5 s, `Unavailable` past it; only "no such file" read as an empty store, any other error `Unavailable`, and an undecodable file moved aside (`notes.json.unreadable-<time>`) and logged, so the store recovers; the file written with `.completeFileProtection` and excluded from backup. The findings file stays as it is: the next G3 on `notes.note-store@ios` (the integrator's, with the high-risk review) sees the new code and settles them. Not built here (no Xcode): the module is compiled by the next G3 and by the integrator.

### 1.7 Gradle pinned and downloaded by the engine (`answers.md` §5)

- [V] The Android pack names `{gradle}` in its commands (`packs/android/pack.yaml`, `adapter:`), and its value comes only from `adapters.android.gradle` of the project's config (`src/core/generate/adapter.ts:51-52`); the notes config holds a path of one machine (`~/.gradle/wrapper/dists/gradle-8.11.1-bin/<hash>/…`). The pack already pins the version (`platform.gradle: "8.11.1"`).
- [P] `src/core/generate/gradle.ts`: the engine knows, for each Gradle version it supports, the SHA-256 of the official distribution (8.11.1: `f397b287…51c6`, as `services.gradle.org` publishes it). When the config gives no `gradle`, the adapter asks `ensureGradle(version)`: from a cache outside the project (`SHERPA_CACHE`, else `~/.cache/sherpa`), `gradle/gradle-<v>/bin/gradle`; when absent, it downloads `https://services.gradle.org/distributions/gradle-<v>-bin.zip`, refuses it unless the hash is the pinned one, unpacks it (`unzip`, through the adapter's `Exec`), and moves it into place. A version the engine has no hash for is refused with a message. A value in the config still wins (a machine without network). Tests inject the fetch and the unzip; no test downloads.
- [P] `sherpa tools gradle [--version <v>]` (RPC `tools.gradle`) makes the download explicit, for CI; the integrator adds the row. The notes config keeps its path until the integrator removes it (question 6).

## 2. Conflicts with recorded decisions

| Decision | What it says | What M10 changes |
|---|---|---|
| 0046 signed approvals; `rolesFor` | G2 on a port: an owner or its port owner | Only its port owner (0080) |
| 0051 behavior packet | A port's packet: "the owner of the port, or an owner of the project" signs | "Its port owner" |
| 0019, interview (M1) | A turn is a question; the transcript is turns of text | Options and a default; a read-back every N answers (0081) |
| 0041 host apps | Hosts outside every gate | Unchanged; permissions declared in the hosts, checked on devices only |
| `answers.md` §6 | "History is a declared variance where it is needed" | Superseded by 4-decisioni §4.1 (confirmed later): one neutral contract with `availableFrom`, no variance. The pilot follows the later decision (question 4) |
| `parallel.md`, machine values | Never in the repository's config | The notes config holds a Gradle path and a simulator of one machine; the pilot's does not; notes is left to the integrator (question 6) |

## 3. Questions whose answers change the work

1. **Who signs a port's G2.** [Recommended] Only `port-owner:<port>`: the plan wants the port's exception packet signed by who writes its modules. Alternative: an owner may sign while nobody holds the port's role. Changes: `rolesFor`, two expectations of `signing.test.ts` and `answers.test.ts` (left as they are for findings), the test people's roles. Not blocking: built with the recommendation.
2. **Read-back by default.** [Recommended] Off unless `limits.interviewReadBack` is set; the pilot sets 4. On by default would change the notes interview (new turns, the brief's turn numbers, the recording). Not blocking.
3. **Who writes the `StepSensor` modules** (the plan lists it under "from the owner"). [Recommended] An agent drafts them after the port is frozen and generated, against the generated interface, with their contract tests; you read them and sign the port's G2 and G3 as `port-owner:steps.step-sensor`. Alternative: you write them. Blocking for G3 of the port, not for this stream: `native/` is left empty.
4. **History and variance.** [Recommended] No variance: `history` gives `availableFrom`, and a day before it is "no data" on both targets. Alternative: `answers.md` §6, a variance for history. Changes the decisions of the pilot and the interview fixture.
5. **The interview's answers** (plan: "from the owner"). [Recommended] `examples/steps/fixtures/interview.yaml` is my reading of `answers.md` §6 (goal default 8,000 steps, 7 days of history, today's steps refreshed while the screen is open); in the real run you answer live and the fixture is only the fallback. Changes the brief the run starts from.
6. **Machine values of the notes config.** [Recommended] The integrator removes `adapters.android.gradle` from the notes config once the pinned Gradle is merged (the engine downloads it), and moves the simulator name to the run's copy. Not done here: it changes the notes sample and `demo.sh`.
7. **The floors of `notes-interview-vague`.** [Recommended] options 0.8, read-back 1, unknowns kept open 1, defaults kept with no floor (reported). Alternative: no floors until a first real measure. Changes only the case file.
8. **Android after a reboot** (a device check of the plan). [Recommended] The module samples `TYPE_STEP_COUNTER` when the app is in front and at boot (`RECEIVE_BOOT_COMPLETED`), and counts a counter lower than the last sample as a reboot; steps taken between the last sample and a reboot while the app is closed are lost, and the decisions say so. A periodic worker would close the gap at the cost of a background job. Changes the module and one decision.

## 4. What this stream builds, in order

1. This study (commit).
2. Tests first: the port's G2 approved by an owner who is not its port owner is refused (and a record of it does not freeze); the M6/M7 negatives that apply to a port, on the pilot's port fixture (a hand edit fails `ir/hand-edited`; the packet passes `packet/language` and carries the exception; the policy refuses on P6); the interview: options and default in the turn and the transcript, a numbered answer recorded with its choice, a read-back after N answers, a read-back citing a turn that is not the developer's refused and asked again; the G0 kind `interview` scored by program with the stand-in; the pinned Gradle: a hash that differs is refused, a cached one is used without download, a version with no hash is refused, the config's value wins.
3. The code of §1.1, §1.2, §1.4, §1.7; decisions 0080 (port owner), 0081 (interview), 0082 (pinned Gradle), 0083 (the pilot sample, the iOS store fixes).
4. `examples/steps` (config, rules, decisions, interview fixture, host apps) and the iOS store fixes.
5. Full suite once at the end.

## 5. The real-model run, for the integrator

After E0 is resumed and closed, on a copy, one run at a time; signatures with `approvers simulate` on the copy (real keys are the final follow-up).

1. `prepare`: copy `examples/steps` to scratch; `sherpa pack install ios` and `android`; set this machine's `adapters` in the copy only (an iPhone and an Android phone, `destination` of the device); `approvers simulate`.
2. G0 on the copy with every case, `notes-interview-vague` included; the owner accepts the baseline (simulated key, on the owner's yes). Estimate $1.5–3 (E0's suite cost $0.5–0.9 a run; the interview case adds about $0.3).
3. `interview steps` live with the owner (fixture as fallback), read-back every 4 answers; `gate run G1`, packet, approve.
4. `ir write steps`; `approvers sign` a second version with `port-owner:steps.step-sensor` for the person who will write the modules (simulated); `scenario propose steps.feature`.
5. G2 per file in freeze order, `ir revise` on findings, the owner at `needs-intent` questions and at the four behavior packets; the port's packet signed by its port owner; `ir freeze`; `ir replay` gives the same bytes; `policy show` on each.
6. The `StepSensor` modules written (question 3); `generate` for both targets; G3 per IR and target with the high-risk review on the port; G4 on `steps.app`.
7. Host apps built and run on the two devices; the checklist of the plan, yes/no per line, with the device model: today's steps grow while walking; goal reached; 7-day history; permission denied; permission restricted; Android count right after a reboot; and the app does not crash at the first sensor call (the permission text is declared).
8. Report: cost per kind of call against 6.4; human minutes; the readability test of M6b on the pilot's packets; the chain's false blocks on the pilot's IR beside M9's; blocking findings classified (fact from the sources / choice of intent); stops.

**Estimated cost at API prices** (rows of 6.4 corrected by E0's measures, `docs/m7/report-m7.md` §3):

| Step | Estimate |
|---|---|
| G0 on the copy, one or two runs | $1.5–3 |
| Interview (15–25 turns with read-backs), brief, G1 | $0.3–0.8 |
| `ir write`, four kinds, with repairs | $2–3.5 |
| `ir revise`, 2–4 rounds a file | $1–3 |
| `scenario propose` | $0.3–0.8 |
| G2 verifier and probe, all rounds | $0.2–0.6 |
| High-risk review, port and domain at G2, port at G3 × 2 | $1–2.5 |
| Generation, ~20 units × 2 targets, repairs | $0.4–1.5 |
| G3 verifiers, 4 IR × 2 targets | $0.2–0.8 |
| **Total** | **$7–17**, under the plan's $25–45 |

The plan's caps hold: stop over $45 or at more than 3 rounds on a file without a freeze. As E0 showed, the number of rounds, not the price of a call, is what can multiply this; the copy's `budgets.run` should be set to 45.
