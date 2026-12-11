# sherpa

A headless engine for spec-driven development of native mobile apps. It turns a developer interview into a versioned intermediate representation (IR), and the IR into SwiftUI and Jetpack Compose code, through gates that programs enforce.

This is a restart from zero. All five milestones of the first pass, M0 to M4, are in the repository. What each contains, how it was verified and what is open is in its report: `docs/m4/report.md`, `docs/m3/report.md`, `docs/m2/report.md`, `docs/m1/report.md`, `docs/m0/report.md`.

## Architecture

```
interview ──► brief ──G1──► IR files (YAML) ──G2──► frozen IR ──► generated code ──G3──► per IR, per target
                              domain · port · feature · composition      │
                                                                         └──G4──► the composition, all targets
G0: the eval suite, before a change of rules, packs, prompts, schemas or models is used
```

- **The IR is the specification.** Four kinds of YAML file, checked by JSON Schema and by a linker, with expressions in CEL. A reference interpreter runs the state machines and use cases of an IR, so every scenario has computed test vectors. `prompts/ir-semantics.md` says how an IR is read; the interpreter is that page in code.
- **Models have roles, and programs judge them.** An interviewer and an IR writer on the spec side, an implementer on the code side, a cheap verifier and an implementer-proxy probe as reviewers. Each role has a pinned model. A reviewer's finding blocks only with evidence a program can check again; a person decides what stays open after two rounds.
- **Gates are code.** G1 on the brief; G2 on an IR (deterministic checks with a mutation score of the scenarios, verifier, probe, a person); G3 on the code of one IR on one target (static checks, build and tests on the frozen vectors, the contract of modules people own, verifier, a person); G4 on a composition (drift, integrated build with end-to-end scenarios, parity between the targets, the approvals of G3). An approval is bound to the hash of what the person was shown.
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

Node.js 20 or later. No command in this block calls a model or needs Xcode or Gradle.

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

The whole flow on the sample, `examples/notes`. The spec side replays a recorded interview and recorded model answers. The code side needs a model provider (see Models) and the tools `examples/notes/.sherpa/config.yaml` names under `adapters`: for iOS, Xcode with the simulator `destination`; for Android, a JDK 17 or later, the Android SDK (`sdk`) and Gradle 8.11 (`gradle`; the generated project has no Gradle wrapper). Android tests run on the JVM, without an emulator.

```sh
S="npm run sherpa --"; R="--root examples/notes"

# Spec side: interview, brief, G1, IR files, G2, freeze.
$S interview notes --fixture examples/notes/fixtures/interview.yaml $R
$S gate run G1 notes $R            && $S approve G1 notes --by "<you>" $R
$S ir write notes $R
for ir in notes.domain notes.note-store notes.feature notes.app; do
  $S gate run G2 $ir $R            # answer what it finds: sherpa finding list|accept|reject
  $S approve G2 $ir --by "<you>" $R && $S ir freeze $ir $R
done

# Code side: generate, G3 per IR and target, then G4 on the composition.
for target in ios android; do
  $S generate --target $target $R  # nothing to do while every unit is current
  for ir in notes.domain notes.note-store notes.feature notes.app; do
    $S gate run G3 $ir --target $target $R && $S approve G3 $ir --target $target --by "<you>" $R
  done
done
$S gate run G4 notes.app $R        # drift, integrated build, parity; complete with every G3 approval
$S metrics $R                      # what it cost
```

The sample is committed frozen, with its code generated under `examples/notes/generated/ios` and `examples/notes/generated/android`, so the code side can be run alone. The approvals of G3 are a person's and are not in the repository: without them G4 passes its first three layers and waits.

## Models

`.sherpa/config.yaml` names a provider and pins a model per role. Providers:

| `provider` | Calls | Needs |
| --- | --- | --- |
| `claude-code` | the `claude` command, once per call, headless | a Claude Code login (a subscription); no API key |
| `anthropic` | the Claude API | `ANTHROPIC_API_KEY`, or a login of the `ant` command |
| any other name | an adapter registered with `registerProvider(name, factory)` | its settings under `providers.<name>` |

A role can use another provider than the rest (`roles.<role>.provider`), which is how a local model would take one role. No adapter for local models is built yet. With `SHERPA_RECORDING=<file>` every command replays recorded answers instead of calling a model.

A model ID is pinned, and there is no fallback model. Once a baseline of the eval suite is accepted (`sherpa eval --accept --by <who>`), a run refuses a role whose model is not the one the baseline measured: run `sherpa eval` with the new model first.

## Commands

Every command takes `--root <dir>` (the repository that holds `.sherpa/`) and `--json`.

| Command | Does |
| --- | --- |
| `sherpa interview <brief> [--request <text>] [--fixture <file>]` | Asks one question at a time, then writes the brief |
| `sherpa gate run G1 <brief>` · `sherpa gate run G2 <ir>` · `sherpa gate run G3 <ir> --target <target>` · `sherpa gate run G4 <composition>` | Runs the layers of a gate up to the first that does not pass |
| `sherpa approve <gate> <artifact> --by <who>` | Records the approval of a person, bound to what they were shown |
| `sherpa finding list\|accept\|reject\|uphold\|dismiss` | The author answers a reviewer's finding; after two rounds a person decides |
| `sherpa question close <brief> <id> --by <who> [--answer <text>]` | Closes an open question with an answer or its default |
| `sherpa decision add <log> <text>` | Appends to a decision log |
| `sherpa ir write <brief>` | The IR writer, from a brief that passed G1 |
| `sherpa ir check` · `link` · `view` · `graph [ir]` · `vectors <ir>` | Deterministic checks, snapshots, Markdown views, Mermaid, test vectors |
| `sherpa ir freeze <ir>` · `sherpa ir bump <ir> patch\|minor\|major` | Freezes after G2; opens the next version with an impact report |
| `sherpa pack install <target> [--force]` | Copies a pack of the engine into `.sherpa/packs/` |
| `sherpa generate [<ir>] --target <target> [--plan]` | Generates code from the frozen IR files; `--plan` only lists the files and where each stands |
| `sherpa drift [--target <target>] [--restore]` | Says where generated code is not what the engine wrote; `--restore` puts back what needs no model |
| `sherpa hook install` | A git pre-commit hook that refuses a commit while generated code is edited by hand |
| `sherpa eval [--case <id,…>] [--keep] [--accept --by <who>]` · `sherpa eval --check` | G0: runs the golden cases and compares with the accepted baseline; `--check` says what changed since |
| `sherpa metrics [--run <run>]` | Cost by role, model and gate, first-pass and test rates, what each gate decided, the state of each target |
| `sherpa serve [--port <port> [--host <host>] [--token <token>]]` | The same use cases over JSON-RPC 2.0 |
| `sherpa status` | Briefs, IR files, approvals, open findings, each target, the last G4, cost |

Exit status: 0 done or passed, 1 failed, 2 usage, 3 waits for a person, 4 paused (budget, provider), 5 refused (redaction).

## The server

`sherpa serve` speaks JSON-RPC 2.0 on standard input and output, one message per line. With `--port` it serves WebSocket on `127.0.0.1` and prints the address with its token on standard error; a client connects to `ws://127.0.0.1:<port>/?token=<token>`.

There is one method per use case, named like its command: `status`, `interview.run`, `gate.run`, `gate.approve`, `finding.list`, `finding.answer`, `finding.decide`, `ir.write`, `ir.check`, `ir.freeze`, `generate.plan`, `generate.run`, `drift.check`, `eval.run`, `metrics` and the rest; `rpc.methods` lists them. Parameters are named as the command names them (`{"gate": "G3", "artifact": "notes.feature", "target": "ios"}`).

Every client receives every event as a notification of the method `event`, with `params.type`:

| `type` | When | Carries |
| --- | --- | --- |
| `stage` | a call that changes the project started, finished or failed | `method`, `artifact`, `phase`, `status` |
| `finding` | a gate found something, or a person answered or decided a finding | `gate`, `artifact`, `id`, `severity`, `status` |
| `approval` | a person approved at a gate | `gate`, `artifact`, `approval`, `by` |
| `log` | an entry was written to the run log | `entry`: a model call with tokens and cost, a retry, a stop, a gate, a generation |

Calls that change the project run one at a time, in order; calls that only read are answered at once.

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
| `src/server/` | The JSON-RPC server: `rpc.ts` the methods and events, `serve.ts` stdio and WebSocket |
| `examples/notes/` | The sample app's repository: `.sherpa/` with configuration, rules, decisions, the frozen IR, strings, tokens, views, tests and approvals; `generated/ios/` and `generated/android/` written by the engine; `native/ios/NoteStore` and `native/android/notestore` written by people; `fixtures/` with the interview and the recorded answers |
| `scripts/` | `demo-m1.sh`, the spec side end to end on a temporary copy of the sample; `schema-reference.ts`, the generator of the IR reference |
| `test/` | Tests; `test/support/stand-in.ts` stands in for the models, `test/support/code-side.ts` for the build tools |

## License

MIT.
