# M6b: study before code

2026-12-12 · the study the brief asks for before code (`docs/review/6-spec-brief.md`, M6b): where each part of M6b touches the code, what conflicts with a recorded decision, the hypothesis that can stop the milestone, and the questions whose answers change the work. Branch `m6b`, from `m6a` (not yet reviewed by the owner, who asked to go on).

Set aside, by the owner's choice (2026-12-12): the push, and the approvers file with real keys. Everything below is built and tested with generated test keys, as in M6a. Three things wait for them and come last: the sample's G3 approved again with a real key, the G0 baseline with real models, the readability test (a person's task, prepared by the engine).

The sample's config asks for a simulator and a Gradle this machine does not have. As agreed, runs on real platform tools use this machine's values ("iPhone 18 Pro", Gradle 8.14.5) in copies of the sample; the repository's config does not change.

Marks: **[V]** verified in the code or by running it; **[P]** what this report proposes; **[H]** a hypothesis the milestone tests.

## 1. Where each part of M6b touches the code

### 1.1 The random walks (the hypothesis that can stop M6b)

- [V] The scenario test templates of both packs (`packs/*/templates/ScenarioTests.{kt,swift}.tpl`) make one test per item of `{{#each scenarios}}` with its `id` and `title`, and each test reads its records from `vectors.json` by `id` (`replay("…")` / `run("…")`). Nothing in the template knows where a scenario came from. **[H] the walks enter with no change to a template's text**: the engine adds the walks to the `scenarios` list of the `scenarioTests` unit's scope and their records to the `scenarios` array of the `featureVectors` unit. To be confirmed on both toolchains in step 3.
- [V] Model units do not see scenarios: their slices (`src/core/generate/plan.ts`, `elementsOf`) hold the type, machine, use case or screen, never `scenarios`. So no model unit changes key. What changes: the key of the `scenarioTests` template unit (its scope is in its key, `plan.ts:196`) and the content of the `featureVectors` data unit. Both are written by a program; neither calls a model.
- [V] The end-to-end tests of the composition use the same template through `from: composition.feature` and the feature's own `scenarios`; [P] the walks are added only on the `scenarioTests` unit, so end-to-end tests keep the written scenarios, as the brief says. Their vectors file (`endToEndVectors`) is a copy of the feature's and will also carry the walks' records, unread.
- [V] The interpreter answers port calls only from the scenario's scripted list, in order, and fails when it runs out (`src/core/interpreter/run.ts:252-253`). [P] New `src/core/interpreter/walks.ts`:
  - a seeded generator (a small PRNG, seed = hash of the IR hash and the walk's index) that starts at each entry and at each screen with parameters drawn from `samples.ts` (`candidates`), then sends events the top screen accepts in its state, with arguments drawn the same way;
  - an `answer` hook on the `Interpreter`, used only by the generator: when a call has no scripted answer, it draws one from the contract (a value of the output type that satisfies the postconditions, or one of the declared errors) and appends it to the walk's `ports` list;
  - a walk that fails in the interpreter (a precondition, a postcondition no value satisfies) is dropped and the next index is drawn; the file records how many were dropped.
  - Each walk is written as an ordinary scenario (`start`, `steps`, `ports`), so the interpreter can run it again exactly and the existing test template replays it.
- [P] Number and length: 30 walks per feature, at most 12 events each (the plan's figure). Stop rule as in the brief: fewer than 10 walks fit in twice the time the tests take today.
- [P] `walks.json` beside `vectors.json` in `.sherpa/tests/<ir>/<version>/`, written at freeze for a feature (`src/core/gates/freeze.ts:113`). Header: `oracle` (the oracle version, a constant in the engine), `ir`, `version`, `irHash`, `seed`. `sherpa walks write <ir>` and `sherpa vectors write <ir>` rewrite them as an explicit event and print which records change. Run once on the sample's frozen features in this milestone, as the plan says.
- [P] Oracle check at the entry of G3 and G4: same `oracle` → recompute both files from the frozen IR, different bytes → `oracle/edited`; another `oracle` → change nothing, `oracle/version`, naming the command to run. A golden test in CI on the sample's oracles fails when the outputs change without a version bump.
- [P] `trace/walk` in G3 layer 1 beside `trace/scenario` (`src/core/gates/g3.ts:123-135`): every walk ID has a `test_<id>` and the test ran. The trace report and the packet show the walks as one line: count, seed, passed.
- [P] Self-test on the mutants: the mutants of `mutate.ts` run on the walks too (re-run each walk on the mutated IR, compare records). The report gives, per feature, the mutants the walks kill and those only the written scenarios kill. [P] It passes when the walks kill at least 80% of the mutants that are not invalid, on the sample's features. The threshold is mine, not the brief's: question 4.
- [P] Walk IDs: `walk01`…`walk30`, so they never collide with a written scenario's ID (the IR schema's ID pattern allows digits; a written scenario named `walk01` is refused by G2 layer 1 with `walks/reserved`).

### 1.2 The behavior packet, the exception packet and the lint (R1)

- [V] Today's G2 packet (`src/core/gates/g2.ts:537-548`) lists the element diff, assumptions, findings, ladder, port, mutation and risk, as keys and IDs (0015). The G3 packet is in `g3.ts:251-261`.
- [V] IR elements carry `title` and `description` (screens, fields, states, events, transitions) and texts are keys of the catalog `.sherpa/strings/<name>.csv` (0010). Guards, `visibleWhen` and derived values are CEL.
- [P] New `src/core/packets/behavior.ts`, rendered by a program from the IR, the previous frozen version, the brief and the interpreter's records:
  - the intent in a sentence (the brief's expected result, or the decision entry the version cites);
  - new and changed scenarios as given/when/then, the outcome being what the interpreter computed (screen, state, visible things, port calls, catalog texts shown);
  - the behavioral diff as before/after sentences, one per transition, node or use-case step that changed;
  - assumptions and downgraded facts; open questions with options and default; the risk, the ladder and the surviving mutants in words;
  - a closing "References" section with the IR identifiers.
  Words come from `title`, `description` and catalog texts. A guard or condition is rendered in words by a small CEL-to-words renderer over the subset the samples use (comparison, `&&`, `||`, `!`, `size`, field and state references by title). [P] An expression outside that subset is not printed: the sentence says the condition cannot be said in words and points to the references, and the packet carries `unrendered`, which a later policy (M7) treats as not attestable.
  - The packet renders the structure the interpreter runs, not only the authors' descriptions: an inverted guard changes the rendered condition even when the transition's description was left as it was.
- [P] `src/core/packets/exception.ts`: the same renderer, plus the reasons the file needs a person (major version, high risk, L4 port, a default turned into an assumption, a role unmeasured) in prose. In M6b there is no policy yet (M7), so every freeze still goes to a person: [P] G2's human layer shows the behavior packet, and adds the exception section for a file in P6's classes (the sample's `notes.note-store` is an L4 port, so its packet goes to its `port-owner`).
- [P] Lint `packet/language` (`src/core/packets/lint.ts`) on the body (all but "References"): refuses YAML syntax (`key: value` at line start, `- {`, `[…]` flow lists), CEL (operators `==`, `&&`, `||`, `!x`, `size(`), dotted paths (`a.b` outside numbers and sentence ends), and any identifier of the IR file and of what it requires (a word equal to an ID). `gate packet` and `gate approve` refuse a packet the lint refuses.
- [P] `gate packet G2` returns the behavior packet in two forms: the structured object (what is hashed and signed) and its text rendering (what a person reads, Markdown); `--format text|json`. The hash binds both, because the text is computed from the object.

### 1.3 Conventions

- [V] Nothing exists yet. Rules (`.sherpa/rules`, 0011) have `side: spec|code` and are a different thing: team rules, not a person's answers.
- [P] `schemas/conventions.schema.json` and `.sherpa/conventions.yaml`: entries `{id: C-001, text, from: <signed answer id>, at}`; append-only like the decision log (an entry is superseded, never edited). Born only from `question close --convention` with a signed answer.
- [P] The file's hash goes into the inputs of the writer and the reviser (their prompts and run log) and into the operation log line (`conventions: <hash>`). The scenario writer gets it in M7. The implementer and the probe are refused it by a test.
- [P] `conventions-changed`: G2 layer 1 notes on a draft written under an older hash; at that file's next version the G2 judges read the whole file, not the diff. A note, not a failure.

### 1.4 The two sides of the decision log

- [V] `schemas/decisions.schema.json` and `src/core/spec/decisions.ts`: entries with `id`, `date`, `decision`, `supersedes`; no side.
- [P] Entries get `side: spec|code` (default `spec`, so existing logs stay valid), `touches: [<element>]` and `change: <id>` (optional until M13). The writer and the reviser receive spec entries, and code entries only when they have `touches`. A test proves the filter.

### 1.5 Questions, the inbox and notification (R9)

- [V] Questions exist in two places: the brief's `openQuestions` with `owner`, `closesAt` (a gate) and `default` (`schemas/brief.schema.json:42-53`), and the reviser's `needs-intent` questions in `.sherpa/questions/<ir>.yaml` (M6a, 0048).
- [P] One question schema for both, with `due` (default `limits.questionDays` working days after it was born), `delegated`, `status: open|closed|parked`, `answer` (signed). `limits.questionDays` and `limits.changeWaitDays` in the config schema, optional with defaults 3 and 10.
- [P] The Change does not exist before M13. Until then the waiting and parked states belong to the question's **subject**, the IR file or the brief: while it has an open question, `ir revise`, `freeze` and `gate approve` on it exit with 3; after `changeWaitDays` with no answer it is `parked` until `sherpa inbox reopen`. This is question 2.
- [P] Due on a file outside P6's classes: the default becomes an assumption recorded in the question and shown in the behavior packet's assumptions (writing it into the IR is the reviser's job from M7). Due on a major, high-risk or L4 file: no default, the subject waits.
- [P] Delegation: a due question is listed for every `owner` of the approvers file.
- [P] `sherpa inbox list` (and RPC `inbox.list`): what waits for a person, by person, with its due date. `sherpa inbox notify`: compares the inbox with the last notification state, kept in the user's settings directory (not in the repository), and runs `notify.command` from `~/.config/sherpa/settings.yaml` for each entry born or due. A `notify` key in any file of the repository is ignored, and a test proves it.

### 1.6 Signed answers

- [V] `finding uphold|dismiss`, `question close` and `decision add` take a free `--by` (M6a left them, as agreed: 0046).
- [P] They take `--key` and are signed like approvals (namespace `sherpa-answer`), by a listed key; `uphold|dismiss` needs an owner, `question close` the question's owner or an owner; `decision add` an owner. `--by` raises an error, as for `gate approve`.

### 1.7 Costs, triage and timeouts

- [V] The run log has `gate` and `generate` events with no duration (`src/core/metrics.ts:68-87`). The implementer's repair loop spends its attempts before it looks at what failed (`src/core/generate/implement.ts:260`).
- [P] `durationMs` on `gate` and `generate` events; `metrics` reports the lead time from a `needs-human` gate to the signed approval of the same packet, and per IR and run the human decisions (signed records) and the interactions (signed answers).
- [P] Triage before the repair loop: when none of the files the compiler names is a writable unit of the IR, the status is `needs-human` and no attempt is spent.
- [V] Timeouts exist per provider (`claude-code` and `openai-compatible`, default 600 s). [P] `roles.<role>.timeoutMs` in the config, passed to the provider; the runner records a timeout as `refused` with reason `timeout`.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M6b changes |
|---|---|---|
| 0015 approvals | The G2 packet is the element diff, assumptions, findings, ladder, port, risk | The behavior packet, in words, with references apart; the lint refuses IR text in the body |
| 0013 scenarios and vectors | Vectors are the records of the written scenarios, frozen at freeze | The feature's vectors unit also carries the walks' records, from `walks.json`; both files carry an oracle version and are recomputed at G3 and G4 entry |
| 0022 G3 | `trace/scenario` for each scenario | Also `trace/walk`; walks as one line in the report and the packet |
| 0026 mutation score | Mutants measured on the scenarios | Also measured on the walks, as the walks' self-test; the G2 score stays on the scenarios |
| 0011 rule sides | Rules have `side` | Decision log entries get a side too; conventions are a third kind of text, from signed answers only |
| 0034 metrics | Metrics read the run log | Add durations, lead time, decisions and interactions |
| 0021 implementer loop | Repair until the attempts are spent | Triage first |

Two gaps, with what I would do:

- **G2 on the sample's frozen files after the packet changes.** The ratified G2 approvals name the hash of the old packet. [P] For a frozen file G2 reports the approval its freeze recorded (its ID is in the file, 0016) and does not match it against a new packet. I verify in step 1 what G2 does today on a frozen file before changing it.
- **The readability test needs ten packets and the sample has six frozen versions** (`notes.app` 0.1.0 and 0.2.0, `notes.domain` 0.1.0, `notes.feature` 0.1.0 and 0.2.0, `notes.note-store` 0.1.0). [P] Five sound packets from five of them; five defective from copies of the feature and the app with one defect each (inverted guard, wrong notice, extra transition, as the plan says), seeded by a fresh agent that has not seen the renderer. The order is shuffled by a program; the key stays sealed until you have answered.

## 3. Questions whose answers change the work

1. **The language of the packets.** You read them, and the readability test measures you reading them. [Recommended] English, the catalog's source language (the sample's texts are English, with Italian beside them): one set of sentence templates now. Alternative: Italian, with the catalog's Italian texts; the sentence templates are written in Italian too, and a second language is a parameter from then on.
2. **Waiting and parked before the Change exists (M13).** [Recommended] They apply to the question's subject (the IR file or the brief), as in 1.5; M13 moves them onto the Change. Alternative: build R9 without the waiting and parked states and leave them to M13.
3. **Notification on this machine.** [Recommended] None configured by me: the tests prove it with a script, and you set `notify.command` in your settings when you want it (for example a macOS notification). Alternative: I configure a macOS notification now.
4. **The walks' self-test threshold.** The brief asks for a self-test on the mutants and gives no number. [Recommended] The walks kill at least 80% of the non-invalid mutants of each sample feature; below that the generator is changed before the walks enter G3. Alternative: report the figure with no threshold.
5. **When you do the readability test.** It takes one to two hours. [Recommended] At the end of M6b, together with the new G3 approval of the sample, once you have the real keys. The packets are ready earlier; the test does not need keys, so you can also do it as soon as the behavior packet exists.

## 4. Order of work

Riskiest first, as the brief says.

1. **Walks.** First the measure: how long the feature's tests take today on both targets, in a copy with this machine's values. Then the generator, the `answer` hook, `walks.json`, the oracle version and checks, `walks write` / `vectors write`, `trace/walk`, the self-test. Run on both targets. If the templates do not take the walks unchanged, or fewer than 10 walks fit in twice the time, stop and bring the choice.
2. **Behavior packet, exception packet, lint**, with G2's human layer on it; the existing versions' packets pass the lint; the frozen-file approvals keep working.
3. **Signed answers, conventions, the two sides of the log.**
4. **Questions, inbox, notification**, waiting and parked.
5. **Durations, decisions and interactions, triage, timeouts.**
6. **The readability test packets** (ten, sealed key), the sample's walks written once, G3 of the sample ready to be approved again.

Each step keeps `npm test` green; tests first for the lint, the oracle checks, `trace/walk` and the signed answers; decisions from 0050 on. No model call is planned except the defect-seeding agent of the readability test (a Claude Code subagent; no API cost).

**Answers, 2026-12-12.** The owner approved this study and chose the recommendation on questions 1 to 4: packets in English; waiting and parked on the question's subject until M13; no notification configured, proved by a test script; the walks kill at least 80% of the non-invalid mutants. Question 5 was not asked separately: the recommendation holds (the readability test at the end of M6b, with the new G3 approval), and the owner may take it earlier once the packets exist.
