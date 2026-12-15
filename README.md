# sherpa

A headless engine for spec-driven development of native mobile apps. It turns a developer interview into a versioned intermediate representation (IR), and the IR into SwiftUI and Jetpack Compose code, through gates that programs enforce.

This is a restart from zero. All five milestones of the first pass, M0 to M4, are in the repository, and a closing pass after them. What each contains, how it was verified and what is open is in its report: `docs/m5/report.md`, `docs/m4/report.md`, `docs/m3/report.md`, `docs/m2/report.md`, `docs/m1/report.md`, `docs/m0/report.md`.

## Architecture

```
interview ──► brief ──G1──► IR files (YAML) ──G2──► frozen IR ──► generated code ──G3──► per IR, per target
                              domain · port · feature · composition      │
                                                                         └──G4──► the composition, all targets
G0: the eval suite, before a change of rules, packs, prompts, schemas or models is used
```

- **The IR is the specification.** Four kinds of YAML file, checked by JSON Schema and by a linker, with expressions in CEL. A reference interpreter runs the state machines and use cases of an IR, so every scenario has computed test vectors. `prompts/ir-semantics.md` says how an IR is read; the interpreter is that page in code.
- **Models have roles, and programs judge them.** An interviewer and an IR writer on the spec side, an implementer on the code side, a cheap verifier and an implementer-proxy probe as reviewers. Each role has a pinned model. A reviewer's finding blocks only with evidence a program can check again; a person decides what stays open after two rounds.
- **Gates are code.** G1 on the brief; G2 on an IR (deterministic checks with a mutation score of the scenarios, verifier, probe, the high-risk reviewer when the IR's risk is high or was lowered since its last frozen version, a person); G3 on the code of one IR on one target (static checks, build and tests on the frozen vectors, the contract of modules people own, verifier, the high-risk reviewer only when `risk.level` is `high`, a person); G4 on a composition, five layers and no approval of its own (`drift`; `integrated`, the build with end-to-end scenarios; `parity` between the targets; `pipeline`, the approvals of G3; `project` for an app or `consumer` for a library); G5 on a release (below). An approval is bound to the hash of what the person was shown.
- **A pack is everything about a platform.** Templates for what holds no expression, stubs and skills for what the implementer writes, tests that replay the vectors, and how the platform's tools are called and read. The engine holds nothing of Swift or Kotlin.
- **Generated code is never edited.** Every file is in a lock with the hash of its inputs. Unchanged inputs mean zero model calls and zero diffs; a changed use case regenerates the units that read it and nothing else; a hand edit is drift, which a pre-commit hook and G4 refuse.
- **One library, two fronts.** `src/core/api.ts` is the surface. The `sherpa` command and the JSON-RPC server call the same functions.

Where to read more:

- [docs/ir-reference.md](docs/ir-reference.md): the IR, field by field, generated from the JSON Schema files (`npx tsx scripts/schema-reference.ts`).
- [docs/packs.md](docs/packs.md): how to write a platform pack.
- [docs/profiles.md](docs/profiles.md): how to write a profile.
- `docs/decisions/`: one entry per choice that is not obvious.
- `docs/prior-state.md`: the earlier implementation, kept outside this repository.

## Try it

Node.js 22 or later; `.nvmrc` names the LTS release the CI runs on, on macOS (the reference) and Ubuntu. No command in this block calls a model or needs Xcode or Gradle.

```sh
npm install
npm test
npm run typecheck
./scripts/demo-m1.sh     # the spec side on a temporary copy of the sample, with recorded answers
npm run sherpa -- ir check --root examples/notes
npm run sherpa -- status --root examples/notes
npm run sherpa -- drift --root examples/notes                               # is the generated code what the engine wrote?
npm run sherpa -- generate --target ios --plan --root examples/notes        # every generated file and where it stands
npm run sherpa -- eval --check --root examples/notes                        # did anything G0 watches change?
```

## From an interview to G4

One command takes the sample from the recorded interview to G4 complete on both targets:

```sh
./scripts/demo.sh --by "<your name>"        # add --keep <folder> to choose where the copy goes
```

It works on a copy of `examples/notes` that it takes back to the beginning (no brief, no IR file, no approval, no generated code), and it calls no model. The spec side replays `examples/notes/fixtures/recording.yaml`, the answers of a stand-in for the models. The code side takes the files models wrote from the generated trees of the repository, by the hash of their inputs (`generate --reuse`), and programs write the rest. The build and the tests are real: Xcode with the iOS simulator, a JDK and Gradle, named by the machine's own values, not by the project: the script wants `SHERPA_IOS_DESTINATION` (the simulator), and the rest comes from your settings or the environment (pack settings of the machine scope, below, 0141). The sample's config holds no machine value, and `adapters` in a config is deprecated. The approvals of G1, G2 and G3 are signed in the copy with an SSH key the script makes for the run and lists, under the name given, in the copy's approvers file; your own keys and settings are not touched.

The script is this sequence, which is also how a project is worked by hand:

```sh
S="npm run sherpa --"; R="--root <project>"

# Spec side: interview, brief, G1, IR files, G2, freeze.
$S interview notes --fixture fixtures/interview.yaml $R     # or --request "<what to build>" with a model
$S gate run G1 notes $R            # then: $S gate packet G1 notes $R, and $S gate approve G1 notes --packet <hash> $R
$S ir write notes $R
for ir in notes.domain notes.note-store notes.feature notes.app; do
  $S gate run G2 $ir $R            # answer what it finds: sherpa finding list|accept|reject
  $S gate packet G2 $ir $R && $S gate approve G2 $ir --packet <hash> $R && $S ir freeze $ir $R
done

# Code side: generate, G3 per IR and target, then G4 on the composition.
for target in ios android; do
  $S generate --target $target $R  # nothing to do while every unit is current
  for ir in notes.domain notes.note-store notes.feature notes.app; do
    $S gate packet G3 $ir --target $target $R && $S gate approve G3 $ir --target $target --packet <hash> $R
  done
done
$S gate run G4 notes.app $R        # drift, integrated build, parity; complete with every G3 approval
$S metrics $R                      # what it cost
```

The sample is committed frozen, with its code generated under `examples/notes/generated/ios` and `examples/notes/generated/android`. Its eight G3 approvals were given on hashes of whole files; since M6a the code of G3 is hashed without header lines (decision 0045), so they no longer match and `sherpa gate run G4 notes.app --root examples/notes` reports them open. They are given again once, signed, at the end of M6b. The sample also has no approvers file yet: its G0 baseline, accepted before M6a, counts once an owner signs `.sherpa/approvers/0001.yaml` and runs `sherpa approvals ratify`; until then a run that calls a real model on the sample stops at G0. The demo scripts do both in their copy, with a throwaway key.

### The sample as an app

The engine writes the app project too (0145): `sherpa generate` writes `generated/ios/App/Notes.xcodeproj` and the Gradle build `generated/android/app/` beside the libraries, and they include the modules people own under `native/`. Each opens and builds in Xcode or Android Studio as it is:

```sh
sherpa generate --target ios --root examples/notes
xcodebuild build -project examples/notes/generated/ios/App/Notes.xcodeproj -scheme Notes -configuration Debug \
  -destination "generic/platform=iOS Simulator" CODE_SIGNING_ALLOWED=NO

sherpa generate --target android --root examples/notes
(cd examples/notes/generated/android/app && ANDROID_HOME=~/Library/Android/sdk gradle assembleDebug)
```

The values of this machine (the simulator, Gradle, the Android SDK) are pack settings: `sherpa target link <target> --set <field>=<value> --per-project`, or the environment (`SHERPA_IOS_DESTINATION`, `SHERPA_ANDROID_GRADLE`, `SHERPA_ANDROID_SDK`). `sherpa target show` says where each value comes from. A project setting (one that shapes the generated code, such as `devices`) comes only from `.sherpa/config.yaml`; an environment variable for it counts only when the command runs with `--allow-env`, and `target show` then marks it `override` (S0-10). Whose app it is (team, app IDs, upload certificate) and which release (version, build) is the owner-signed release record (`sherpa target link`, `sherpa release cut`), and G5 checks it before a release (0142, 0147).

## Models

`.sherpa/config.yaml` names a provider and pins a model per role. Providers:

| `provider` | Calls | Needs |
| --- | --- | --- |
| `claude-code` | the `claude` command, once per call, headless | a Claude Code login (a subscription); no API key |
| `anthropic` | the Claude API | `ANTHROPIC_API_KEY`, or a login of the `ant` command |
| `openai-compatible` | any server that speaks the chat-completions protocol of OpenAI: Ollama, LM Studio, llama.cpp, vLLM, hosted services | `providers.<name>.baseUrl`; `apiKeyEnv` when the server wants a key |
| any other name | an adapter registered with `registerProvider(name, factory)` | its settings under `providers.<name>` |

A role can use another provider than the rest (`roles.<role>.provider`), which is how a local model takes one role:

```yaml
models:
  qwen2.5-coder:32b: {inputPerMTok: 0, outputPerMTok: 0}
providers:
  ollama: {adapter: openai-compatible, baseUrl: "http://localhost:11434/v1"}
roles:
  implementer: {model: "qwen2.5-coder:32b", provider: ollama, maxTokens: 16000}
```

`structuredOutput: json_object` is for a server that promises JSON but takes no schema; the engine checks every structured answer against its schema itself, whatever the server promises. A key is never in a file: `apiKeyEnv` names the environment variable that holds it. With `SHERPA_RECORDING=<file>` every command replays recorded answers instead of calling a model. With a recording, `--now <ISO>` (or `SHERPA_NOW`) starts the engine's clock at that instant and lets it run, for tests and demos on a copy; it is refused without a recording and on the engine's own `examples/notes` (0174). `npx tsx scripts/prepare-copy.ts <folder>` makes such a copy of the sample: a git repository, a simulated signer, and the brief's `Q-1` answered, so its files do not park from 2026-12-24.

A model ID is pinned, and there is no fallback model. Once a baseline of the eval suite is accepted (`sherpa eval --accept`, signed by an owner), a run refuses a role whose model is not the one the baseline measured: run `sherpa eval` with the new model first. A call answered by another model than the pinned one is refused (`model-mismatch`); a dated ID of the pinned model (`<id>-YYYYMMDD`) is the same model. `anthropic` and `openai-compatible` report the model of each answer; `claude-code` reports none of its own, so the engine reads it from the keys of the command's `modelUsage`. Every call in the run log says who answered (`answeredBy`, `null` when the provider does not say).

The roles: `interviewer`, `irWriter`, `verifier`, `implementerProxy`, `implementer`, `escalationImplementer`, `highRiskReviewer`, and since M6a `irReviser` (`sherpa ir revise`). `scenarioWriter` (flow A and flow B, `scenario propose`, `expect transcribe`) and `diffReader` (flow B) are in use. `budgets.change` (`soft`, `hard`, `softHighRisk`, `hardHighRisk`) holds the cost caps of a flow: past one, the step stops with exit 3 and waits for a person. `soft` and `hard` are read before the diff reader, the scenario writer and the reviser; before Verify, the Result packet and the Result the high-risk pair is read instead for a high-risk IR. `budgets.run`, `budgets.ir` and `budgets.gate` pause a run with exit 4.

## Commands

Every command takes `--root <dir>` (the repository that holds `.sherpa/`) and `--json`.

| Command | Does |
| --- | --- |
| `sherpa interview <brief> [--request <text>] [--answer <text>] [--fixture <file>]` | Asks one question at a time, then writes the brief. Without a terminal it prints the open question and exits with 3; `--answer` answers it and goes on. A question may offer up to four options and a default, shown as a numbered list: an answer that is a number or "default" takes that option. With `limits.interviewReadBack: N` in the configuration (N at least 2; absent, none) the interviewer reads back what it understood after every N answers, each point citing the answers it rests on, and the developer confirms or corrects; read-backs do not count against `limits.interviewQuestions` |
| `sherpa gate run G1 <brief>` · `sherpa gate run G2 <ir>` · `sherpa gate run G3 <ir> --target <target>` · `sherpa gate run G4 <composition>` | Runs the layers of a gate up to the first that does not pass. In G2, once a version has been reviewed `limits.g2Reviews` times (default 3) or the reviser has asked `limits.reviserQuestions` questions about it (default 8), every blocking finding still open goes to a person, who upholds or dismisses it (decision 0059 §14) |
| `sherpa gate packet <gate> <artifact>` · `sherpa gate approve <gate> <artifact> --packet <hash> [--key <file>]` | Shows what a person approves and its hash; then records their approval of that packet: with the git author when the project does not sign (`signing: none` in `.sherpa/config.yaml`, the default), or signed with their SSH key when it does (`signing: ssh`; never a key they did not name). A packet that changed in between is refused. At G2 the packet is the behavior packet, printed as text: the intent, the new and changed scenarios as given, when and then with what the interpreter computed, what changes in behavior before and after, assumptions, open questions, risk, the ladder and the changes no scenario notices, in words, with the identifiers in a closing "References" section. `packet/language` refuses a body with YAML (a line that starts with `**` is exempt), CEL, dotted paths, or IDs of the IR that have the shape of an identifier (a capital inside, a digit, `_` or `-`; an ID that is a plain word, such as `notes`, passes); a file a policy may never attest (major version, high risk, lowered risk, L4 port, a capability that is new or whose usage text changed, a new use of data) carries the reasons and who signs. G2 on a port is approved by its port owner only (`port-owner:<port>` in the approvers file), the person who writes its modules: an approval by anyone else, an owner included, is no approval and the port does not freeze |
| `sherpa approvers list` · `sign <people.yaml> [--key <file>]` · `trust` · `simulate` | Who may sign, in a project that signs its acts (`signing: ssh`; there are no roles, 0178): `.sherpa/approvers/`, a chain of versions each signed by a person of the one before; `trust` records the first version as a root in your settings, outside the repository. `simulate`, on a copy with no approvers file, sets `signing: ssh` and makes a throwaway signer `simulated-owner`, signs, trusts and ratifies with it, and prints its key: for work before the real approvers exist, never for a real project |
| `sherpa approvals ratify [--key <file>]` | An owner accepts once the approvals and the G0 baseline made before M6a, by the hash of their text |
| `sherpa finding list\|accept\|reject\|uphold\|dismiss` | The author answers a reviewer's finding; after two rounds a person who may approve the gate decides, signed with their key (`--key`); on a port, an owner may uphold or dismiss G2's findings too, though only its port owner approves. A guess of G2's probe goes to a person at once (0161): `uphold` answers it (the reason is the answer, and the IR is revised), `dismiss` closes it with a reason that starts with "answered by"; both are kept in `.sherpa/calibration/guesses.yaml` |
| `sherpa question close <brief> <id> [--answer <text>] [--convention <text>] [--key <file>]` | Closes an open question with an answer or its default, signed with the owner's key (`--by` is refused: a typed name proves nothing). With `--convention`, the answer also becomes an entry of `.sherpa/conventions.yaml`, which the IR's authors read |
| `sherpa policy show <IR> [--version <v>]` | The policy's verdict on each frozen version, written at freeze beside the person's approval, **in shadow**: it decides nothing. Eight conditions computed by programs, each with its evidence: P1 deterministic checks and a replayable draft; P2 scenarios by the scenario writer, shown in a signed packet, locked; P3 mutation score over `limits.mutationScore` and no surviving change to a changed element; P4 coverage both ways, no new assumption, no downgraded fact; P5 no open blocking finding of the verifier or the probe; P6 no reason for an exception packet and no new variance; P7 every judge measured by G0 over its floors on what the baseline accepted (`unmeasured` when no case measures it); P8 no attempt limit or budget exhausted. The verdict is `attest`, `refuse` or `unmeasured` |
| `sherpa policy show <IR> --gate G3 [--target <target>]` | The policy's verdict on the code of an IR at G3, on one target or all, written beside each approval, also **in shadow** |
| `sherpa scenario propose <IR> [--intent <text>]` | The scenario writer adds scenarios to a draft feature. Its context is built by program from an allowlist: the brief, the decisions in force, the conventions, the feature's vocabulary (screens, states, events, elements, fields, texts, the types and operations it requires) and its scenarios; never transitions, guards, use-case steps, conditions, code paths or a diff reader's output, and the call is refused before it is made if the context would hold one. The scenarios are added as a recorded operation; each is run on the draft, and one that fails is a disagreement for G2. At freeze every scenario is locked: a later version that changes or removes one fails G2 with `scenario/locked` |
| `sherpa inbox list` · `sherpa inbox notify` · `sherpa inbox reopen <brief\|IR> <id> [--key <file>]` | What waits for each person: the open questions of the briefs and those the reviser asked about an IR, with due dates (`limits.questionDays` working days, default 3); once due every owner may answer. An IR with an open question of the reviser waits: `ir revise`, `ir freeze` and `gate approve` on it exit with 3. Once due, a file a policy may attest takes the default as an assumption shown in its packet; a major, high-risk or L4 file keeps waiting. After `limits.changeWaitDays` (default 10) with no answer the subject is parked until `inbox reopen`. `notify` runs `notify.command` of your settings (`~/.config/sherpa/settings.yaml`, never a file of the project) once per question born, due or parked |
| `sherpa flow create <brief> --request <text>` · `sherpa flow create --irs <a,b>` | **Flow A the first time** (decision 0170): a new app from an interview (the interviewer asks, `flow answer` answers), then G1 on the brief, the IR writer, the scenario writer, Verify (G2's checks that block), one Result and G4. From drafts made with `ir edit`, the same from Verify on. Two decisions are expected, the brief and the Result; the engine does not cap them, and a question, a probe's guess or an exception packet adds more |
| `sherpa flow spec <intent> --ir <IR> [--key <file>]` · `sherpa flow spec --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]` · `sherpa flow spec <request> --brief <brief>` | **Flow A on an existing app**: from your intent on a frozen feature (signed at once; then scenarios, Behavior, the reviser, Verify), as a refactor the engine makes with no model call (a rename of a top-level element and its references, with the derived names you tick; then Verify; decision 0181), or for a new feature from an incremental interview on the brief (decision 0172). Then one Result and G4. You never edit the IR yourself (S1-18) |
| `sherpa flow preview --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]` | What that refactor would change, made in a copy: the new versions it opens (major when it renames what the IR provides), every value it changes, the prose that names the element (told, not changed), and the derived names to tick. Writes nothing. Refused as the flow would be: `rename/collision`, `rename/ambiguous`, `rename/not-element`, `rename/name`, `rename/breaks` (a check would fail after), `rename/not-derived`, `rename/draft` (another change holds a draft); exit 5 |
| `sherpa flow code <target> <patch>\|--diff-file <file> [--intent <text>] [--blind] [--ir <id>] [--branch] [--worktree <dir>]` | **Flow B**: your edit of one target's code, back to the specification and to both targets. The token rung first, by program; else M8's backport (decisions 0060–0064): the diff reader asks, you answer and say your intent, the scenario writer proposes what discriminates, you sign Behavior, the reviser revises, C2, C3 and the walks run on the code, and a divergence is a question. A backport goes to Result only after its checks pass |
| `sherpa flow status <CH-n>` · `sherpa flow next <CH-n>` | Where a flow stands: its phase on the shared spine (`interview`, `brief`, `g1`, `diff`, `backport`, `ir`, `g2`, `freeze`, `generate`, `g3`, `g4`, `done`), who must act and on what (exit 3), and its one next machine step; `next` runs that step. Ctrl-C during a long step cancels it between its parts (exit 4) |
| `sherpa flow answer <CH-n> <answer> [--question <Q>]` · `sherpa flow approve <CH-n> <hash> [--fate ...] [--reason ...] [--key <file>]` | You answer what the flow asks (the interviewer, the diff reader); you sign what it waits for, by the hash it showed: the brief at G1, the Behavior packet, or the Result, one signature that freezes, writes the code of both targets again and approves every G3 it named. A hash that differs from what was shown is refused |
| `sherpa flow intent\|resolve\|decide\|rebase\|show\|count\|cost …` | Your intent, signed; a divergence answered (`code`, `intent` or `platform`); an owner's decision on an exception packet (`freeze` makes the flow ready; `close` and `park` both close it, and differ only in the outcome's words); the new base of a flow that is behind (its decisions no longer count); the record (`.sherpa/changes/<CH-n>.yaml`, the session record of both flows); decisions and interactions with human minutes; the three numbers: dollars, machine minutes and people |
| `sherpa flow open\|read\|scenarios\|revise\|check\|verify\|packet\|behavior\|result-packet\|result\|ready …` | Advanced: one step of a flow by its name, as `flow next` would run it, for scripts and E1 |
| `sherpa change <step> …` | Deprecated (decision 0171): the same as `sherpa flow <step>`, kept for one version; it says so on standard error |
| `sherpa e1 table` | E1's table per change (plan 4.2), from each change's record, its run log and `.sherpa/changes/<CH-n>/measures.yaml`, with the sequential rule, the return criterion and the economic stops: `.sherpa/reports/e1.yaml` and `e1.md` |
| `sherpa expect transcribe <IR> <file>` · `sherpa expect check <IR> <file>` | An expectation held aside, turned into scenarios by the scenario writer in a new context that holds only its text and the IR's vocabulary, printed and not added to the IR; then scenarios of a YAML file (`scenarios:`) run on the frozen IR in the interpreter, exit 1 when one fails |
| `sherpa decision add <log> <text> [--side spec\|code] [--touches <a,b>] [--key <file>]` | Appends a decision signed by an owner. A `code` entry is a platform's own choice; the IR's authors read it only when it names the elements it touches |
| `sherpa ir write <brief>` | The IR writer, from a brief that passed G1: the IR files, and the catalog of the texts they name. One kind of file per call, in the order files freeze (domain, ports, feature, composition), each call seeing the files written before it; a feature is written without scenarios, which `scenario propose` adds. From the second attempt a file the checks refuse is repaired with the reviser's operations, recorded in its log, never written whole again |
| `sherpa ir check` · `link` · `view` · `graph [ir]` · `vectors <ir>` | Deterministic checks, snapshots, Markdown views, Mermaid, test vectors |
| `sherpa ir views <ir>` | The accessibility tree the view tests of a feature must read after every step of its scenarios, computed by the interpreter: each visible node in reading order, its kind, role, label and whether it is enabled. With `viewTests: true` in the configuration (off by default; the sample sets it, on both targets) the packs write `views.json` and a view test per feature, and G3 compares every step's tree with the IR's (`view/hidden`, `view/missing`, `view/label`, `view/enabled`, `view/order`, `view/extra`, `view/unobserved`) |
| `sherpa ir freeze <ir>` · `sherpa ir bump <ir> patch\|minor\|major` | Freezes after G2; opens the next version with an impact report |
| `sherpa ir revise <ir>` | The reviser (`irReviser`) answers the open findings of G2 on a draft: operations on its elements (`{file, op, at, yaml}`, recorded in the operation log), a rejection with a quote a program finds, or a question to a person with options and a default (`.sherpa/questions/`) |
| `sherpa ir replay [<ir>]` | Applies again the recorded operations of each draft (`.sherpa/ir/operations/`), with no model, and compares the bytes; named, a frozen IR replays the chain that ended in its freeze (decision 0059 §20); G2 fails with `ir/hand-edited` on a draft that is not the end of its log |
| `sherpa pack install <target> [--force]` | Copies a pack of the engine into `.sherpa/packs/` |
| `sherpa generate [<ir>] --target <target> [--plan] [--reuse <tree>] [--cold]` | Generates code from the frozen IR files; `--plan` only lists the files and where each stands; `--reuse` first takes the files models wrote in another generated tree, by the hash of their inputs; `--cold` writes every model unit again from the IR alone, in a copy that is thrown away, with no cache: it proves the IR suffices and changes nothing in the project. Exits with 3 when an IR waits for a person: a spec gap, a defect of a test, attempts exhausted, or an escalation of code people write |
| `sherpa generate --target <target> --cold --proof [--k <n>] [--units <a,b>]` | The cold proof: the units it chooses (those a repair wrote most often in the runs on record, then the longest slices; or the units named) are written from nothing `k` times (default 3), each on a fresh copy, with every other unit as it is. It holds when every run passes its check with no repair of a chosen unit; the report is `.sherpa/reports/cold-proof-<target>.yaml` |
| `sherpa hand adopt <file> --target <target> --rung seed\|unit [--reason <reason>] [--owner <person>] [--key <file>]` · `hand declare <file> --target <target> [--note <text>]` · `hand decide <file> keep\|accept\|adapt --target <target> [--key <file>]` · `hand cap <ir> --target <target> [--key <file>]` · `hand list` · `hand notify` | Code people write in a generated file, kept by a signed record (`.sherpa/units/`). `adopt` keeps a person's bytes as a seed (they stay while they pass the IR's checks and give way to the IR when they do not; a cold generation of the IR must pass) or as a unit (kept with a reason, `pack-gap`, `model-capability`, `platform-quirk` or `neutral`, and an owner; checked again by a program when its inputs change, escalated to its owner when it fails); never a template, a data file or a test. `declare` marks an edit as work in progress: it passes the hook, and G3 and G4 refuse it until it is adopted or taken back. `decide` is the owner's answer to an escalation: keep the code (refused when it fails the new contract), accept the proposal, or adapt (what the person put in the tree). `cap` is an owner's signed acceptance of more units on one IR and target than `limits.personUnits` (default 2), without which G4 waits. `list` shows every record and the counts; `notify` runs `notify.command` of your settings once per event |
| `sherpa tools ensure [<target>] [--tool <name>]` | Fetches ahead the tools the packs pin (Gradle for Android) into your cache (`SHERPA_CACHE` or `~/.cache/sherpa`), each refused unless its SHA-256 is the one the pack holds. Without the command the download happens at the first build that needs it |
| `sherpa tools gradle [--version <v>]` | Deprecated, kept for one version: `sherpa tools ensure android --tool gradle` |
| `sherpa target show [<target>] [--app <composition>] [--env <env>] [--group <g>]` | Every setting the packs declare, by target: its value or reference, its scope (`identity`, `project`, `machine`, `person`, `secret`) and where it came from |
| `sherpa target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--per-project] [--key <file>]` | Sets settings. An identity field (team, app IDs, upload certificate) writes a new version of the app's release record, signed by an owner; a machine value goes to your settings, for this project with `--per-project` |
| `sherpa target unlink <target> <field>[@<env>] ... [--app <composition>] [--per-project] [--key <file>]` | Removes settings, the same way |
| `sherpa target secret <target> <field> (--ref <ref> \| --prompt)` | Records where a secret is (`keychain:`, `env:`, `file:`), never its value; `--prompt` stores it in your OS store. Over the server only `ref` is taken |
| `sherpa target check [<target>] [--app <composition>] [--env <env>] [--online]` | What G5's record, store floors and local signing checks would say; builds and signs nothing. Exit 0, 1 or 3 as a gate |
| `sherpa release cut <app> <version> [--key <file>]` | A new version of the release record: the version, and the next build number, the same on every target; an owner signs. A version below the current one is `release/monotonic` |
| `sherpa release show [<app>]` | The release record's head and history, and why it does not hold, if it does not |
| `sherpa release propose [<app>]` (or `release cut <app>` with no version) |  what the next release must at least be, and why (for a library, from its public surface: a removed element asks a major), and nothing is cut |
| `sherpa delivery show [<app>]` | How each target delivers the composition: its form, `app` or `library`, whether the pack offers it, and whether it comes from the brief, the config or the default (M17). The library's packaging is the pack's: `spm` on iOS and `maven` on Android work; `xcframework` is declared but does not work yet |
| `sherpa library surface <app> --target <target>` | A library's public surface on a target, as its `api.json` holds it; G4 `consumer` builds a consumer app against the staged library alone, and G5 checks a library's release with its registry token only in the environment (M17) |
| `sherpa app facts <composition> --target <target>` | The neutral facts of an app on a target, from which the packs derive permissions, usage texts and privacy declarations: capabilities, data, ports, icon, languages |
| `sherpa replay` | What `generate` would write, remove and call on every target, computed with no model and no tool, the drift, and the replay of every draft. Exits with 1 when anything would change; the CI runs it on a second clone of the commit (`scripts/replay.ts`) |
| `sherpa vectors write <ir>` | Computes the vectors of a frozen IR again with the engine's oracle version and rewrites `vectors.json` if they differ, listing the records that change. An explicit event: the tests change at the next `generate`, and G3 opens again. G3 and G4 fail with `oracle/edited` on stored vectors that are not what the engine computes, and with `oracle/version` on vectors of another oracle version, naming this command |
| `sherpa walks write <ir>` | The same for the random walks of a frozen feature (`walks.json`): 30 walks from a seed derived from the IR's content, each a start, events and port answers drawn from the contract, with the records the interpreter computed. The feature's scenario tests get one test per walk, with no change to a pack's template; G3 fails with `trace/walk` when a walk has no test or its test did not run |
| `sherpa lock migrate [--target <target>]` | Rewrites a lock made before M6a: hashes of the body without the header line, each file validated under the key it was written under. Refuses, and writes nothing, while a file is not what its lock says |
| `sherpa drift [--target <target>] [--restore]` | Says where generated code is not what the engine wrote; `--restore` puts back what needs no model |
| `sherpa hook install` | A git pre-commit hook that refuses a commit while generated code is edited by hand |
| `sherpa eval [--case <id,…>] [--keep] [--accept [--key <file>]]` · `sherpa eval --check` | G0: runs the golden cases and compares with the accepted baseline; `--accept` signs a passing result as the new baseline, with an owner's key; `--check` says what changed since |
| `sherpa eval --blocked` | The roles a real run may not call now, each with the groups of G0's fingerprint that changed since the accepted baseline; exits with 1 when any is blocked. The `profiles` group is the engine's profiles only: a profile of the project (`.sherpa/profiles/`) is not in the fingerprint |
| `sherpa eval --canary [--case <id,…>] [--keep]` | Runs the judges' cases again with the models as they are and compares each with the same case of the accepted baseline. It accepts nothing and blocks nothing: the result is written under `.sherpa/evals/canary/`, and the policy's P7 reads a role whose case fell as drifted until a new baseline is accepted |
| `sherpa metrics [--run <run>]` | Cost by role, model and gate, first-pass and test rates, what each gate decided, the state of each target; how long gates and generation took, the lead time from a gate that waits for a person to the approval of that packet, and what people did (decisions: signed approvals; interactions: signed answers), per IR and in all |
| `sherpa gate run G5 <composition>@<target>[:<env>]` | The release gate of an app on a target (0147), seven layers: the release record (`record`), G4 passed and complete (`g4`), store floors (`floors`), local signing checks (`local`), the signed package (`package`), the online checks (`online`, only with `--online` or `release.online: required`), and an owner's approval (`approval`; `gate packet` and `gate approve` take G5 too) |
| `sherpa ir read <ir> [--view yaml\|markdown]` | An IR file's text, or its Markdown view, with the version of the file (`sha256:` of its bytes) |
| `sherpa ir refs <ir> <element>` | Where a top-level element is named: its declaration, the references in its file and in the files that require it, and the prose that mentions it, each with its line |
| `sherpa serve [--port <port> [--host <host>] [--token <token>] [--token-file <file>]] [--watch <seconds>]` | The same use cases over JSON-RPC 2.0, for an IDE: [the protocol](docs/protocol.md) |
| `sherpa workspace` | Everything an IDE's tree shows, in one answer: briefs, IRs with the versions of their files, the last run of each gate, findings, approvals, changes, the inbox, code people write |
| `sherpa file read <path>` | A file of the project with its version; not `.git/`, not the cache, not a link out of the root, at most 4 MiB |
| `sherpa status` | Briefs, IR files, approvals, open findings, each target, the last G4, cost |

Exit status: 0 done or passed, 1 failed, 2 usage, 3 waits for a person (a flow past a cap of `budgets.change` too), 4 paused (a `budgets.run`, `ir` or `gate` budget, a provider, a cancel), 5 refused (redaction).

## Hooks and optional ports

- **Neutral hooks.** A feature may declare `hooks`: points of a screen (a node, or the screen's `appear`, `disappear`, `foreground`, `background`) where a platform may add something visual, an animation, accessibility or performance, with the reason the IR cannot say it. Their names are neutral (`l0/platform-name` refuses a platform's word in a hook ID). The packs write a registry with one empty default per hook; people write the bodies under `native/<target>/hooks/`. G3 refuses a body of no declared hook (`hook/undeclared`), an import off the pack's allowlist (`hook/import`) and a line that reaches the state holder (`hook/state`), then runs the tests with the bodies installed: what they observe must equal the run without them (`hook/observation`).
- **Optional ports.** A port with `optional: true` gives each operation that has a result a `default` (a constant, or an error the operation declares), checked against the contract (`port/optional-default`). A target may then have no module for it: the packs write `Default<Port>`, and G3 runs the contract cases on the default's answers (`contract/default`).

## The server

`sherpa serve` is how an IDE drives the engine: every use case of the CLI is a JSON-RPC 2.0 method, and [the protocol](docs/protocol.md) is the reference to code against (transport, handshake, every method with its parameters, result, errors and exit code, every event, examples). In short:

- **Transport.** Standard input and output, one message per line; or WebSocket with `--port`, on `127.0.0.1`, with a token (`?token=` or `Authorization: Bearer`), written with the URL to `--token-file` (mode 0600) and to standard error.
- **Handshake.** The first call of every connection is `rpc.hello {"protocol": "1.1"}` (protocol 1.1.0: the `flow.*` methods; `change.*` stay one version as deprecated aliases, decision 0171); a version of another major, or of a later minor, is refused. `rpc.describe` gives the method table as data.
- **Methods** are named like their commands (`gate.run`, `ir.freeze`, `flow.next`, …; `generate --cold --proof` is `generate.coldProof`, `policy show --gate G3` is `policy.showG3`, `replay` is `replay.run`). Parameters are named; an unknown one is refused.
- **Order and concurrency.** Writes run one at a time, in order; reads are answered at once. A write may name the version of the artifact it was based on (`base`); a stale one is refused with the live version (-32001).
- **Long calls** report `progress` and are cancelled with `rpc.cancel`, as a pause (exit 4).
- **Events**: `stage`, `progress`, `finding`, `approval`, `waiting`, `workspace`, `inbox`, `release`, `log`; the periodic check (`--watch`, 30 s) tells changes made outside the server, the inbox's changes, and store floors and signing material that fall due.
- **Signing** happens on the server's machine with the person's key, named by its path (best, an agent-held key confirmed per use); key material is refused, and a connection that is not on this machine cannot sign.

`scripts/ide-client.ts` is a client with no CLI that runs flow B from the hand edit to G4 through the server, looping on `flow.status` and `flow.next`. [The IDE guide](docs/ide-guide.md) is what to build an IDE from: the two flows, the call sequence, where a person acts, the events and the screens.

## Layout

| Path | Holds |
| --- | --- |
| `schemas/` | JSON Schemas: the four IR kinds, brief, interview, decision log, rules, configuration, finding, approval, pack, profile |
| `prompts/` | The system prompt of each model role, and `ir-semantics.md`, how an IR is read |
| `profiles/motion/` | The `motion` profile (L1) |
| `packs/ios/` | The SwiftUI pack |
| `packs/android/` | The Jetpack Compose pack |
| `evals/cases/` | The golden cases of G0, run on a copy of the sample |
| `src/core/` | The library. `api.ts` is its surface; no module assumes a terminal |
| `src/cli/` | The `sherpa` command |
| `src/server/` | The JSON-RPC server: `rpc.ts` the method table, the events and the handshake; `serve.ts` stdio and WebSocket; `protocol-doc.ts` the generated sections of `docs/protocol.md` (`npx tsx scripts/protocol.ts`) |
| `examples/steps/` | The pilot (M10), a step counter with a sensor port, as far as no model and no signature is needed: configuration without machine values (`limits.interviewReadBack: 4`), rules, the owner's decisions, and the interview fixture |
| `examples/notes/` | The sample app's repository: `.sherpa/` with configuration, rules, decisions, the frozen IR, strings, tokens, views, tests and approvals; `generated/ios/` and `generated/android/` written by the engine; `native/ios/NoteStore` and `native/android/notestore` written by people; `fixtures/` with the interview and the recorded answers |
| `scripts/` | `demo.sh`, the sample from the recorded interview to G4 on a temporary copy; `demo-m1.sh`, its spec side alone, which needs no platform tool; `schema-reference.ts`, the generator of the IR reference; `replay.ts`, what the CI's `replay` job runs on a clean clone |
| `test/` | Tests; `test/support/stand-in.ts` stands in for the models, `test/support/code-side.ts` for the build tools |

## License

MIT.
