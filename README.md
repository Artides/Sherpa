# sherpa

A headless engine for spec-driven development of native mobile apps. It turns a developer interview into a versioned intermediate representation (IR), and the IR into SwiftUI and Jetpack Compose code, through gates that programs enforce.

This is a restart from zero. Milestones M0 to M3 are in the repository:

- **The spec side (M0, M1).** An interview becomes a brief, the brief passes gate G1, a model writes the IR files, each passes gate G2 and is frozen with its scenarios and test vectors, and every IR has a Markdown view with Mermaid diagrams.
- **The iOS slice (M2).** The SwiftUI pack turns frozen IR files into a Swift package: programs write what holds no expression, an implementer model writes the rest, and the tests replay the frozen vectors. Gate G3 checks the result.
- **The Android slice (M3).** The Jetpack Compose pack turns the same frozen IR files into a Gradle project, with nothing of Kotlin or Swift in the engine: a pack says how its code and its tools are read. G2 now measures the scenarios by mutation. The app shell, the parity gate G4 and the JSON-RPC server (M4) are not built.

Where to read more:

- `docs/m3/report.md`: what M3 contains, how it was verified, what is open. `docs/m2/report.md`, `docs/m1/report.md` and `docs/m0/report.md` do the same for the earlier milestones.
- `docs/packs.md`: how to write a platform pack.
- `docs/decisions/`: one entry per choice that is not obvious.
- `docs/prior-state.md`: the earlier implementation, kept outside this repository.

## Try it

Node.js 20 or later. No command in this block calls a model or needs Xcode or Gradle.

```sh
npm install
npm test                 # 215 tests
npm run typecheck
./scripts/demo-m1.sh     # the spec side on a temporary copy of the sample, with recorded answers
npm run sherpa -- ir check --root examples/notes
npm run sherpa -- generate --target ios --plan --root examples/notes       # every generated file and where it stands
npm run sherpa -- generate --target android --plan --root examples/notes
```

The sample in `examples/notes` is frozen and its code is generated and committed under `examples/notes/generated/ios` and `examples/notes/generated/android`. To build and test it, and to run G3, you need a model provider and the tools `examples/notes/.sherpa/config.yaml` names under `adapters`: for iOS, Xcode with the simulator `destination`; for Android, a JDK 17 or later, the Android SDK (`sdk`) and Gradle 8.11 (`gradle`; the generated project has no Gradle wrapper). Android tests run on the JVM, without an emulator.

```sh
npm run sherpa -- generate --target ios --root examples/notes          # nothing to do: every unit is current
npm run sherpa -- gate run G3 notes.feature --target ios --root examples/notes
npm run sherpa -- generate --target android --root examples/notes
npm run sherpa -- gate run G3 notes.feature --target android --root examples/notes
```

## Models

`.sherpa/config.yaml` names a provider and pins a model per role. Providers:

| `provider` | Calls | Needs |
| --- | --- | --- |
| `claude-code` | the `claude` command, once per call, headless | a Claude Code login (a subscription); no API key |
| `anthropic` | the Claude API | `ANTHROPIC_API_KEY`, or a login of the `ant` command |
| any other name | an adapter registered with `registerProvider(name, factory)` | its settings under `providers.<name>` |

A role can use another provider than the rest (`roles.<role>.provider`), which is how a local model would take one role. No adapter for local models is built yet. With `SHERPA_RECORDING=<file>` every command replays recorded answers instead of calling a model.

## Commands

Every command takes `--root <dir>` (the repository that holds `.sherpa/`) and `--json`.

| Command | Does |
| --- | --- |
| `sherpa interview <brief> [--request <text>] [--fixture <file>]` | Asks one question at a time, then writes the brief |
| `sherpa gate run G1 <brief>` · `sherpa gate run G2 <ir>` · `sherpa gate run G3 <ir> --target <target>` | Runs the layers of a gate up to the first that does not pass |
| `sherpa approve <gate> <artifact> --by <who>` | Records the approval of a person, bound to what they were shown |
| `sherpa finding list\|accept\|reject\|uphold\|dismiss` | The author answers a reviewer's finding; after two rounds a person decides |
| `sherpa question close <brief> <id> --by <who> [--answer <text>]` | Closes an open question with an answer or its default |
| `sherpa decision add <log> <text>` | Appends to a decision log |
| `sherpa ir write <brief>` | The IR writer, from a brief that passed G1 |
| `sherpa ir check` · `link` · `view` · `graph [ir]` · `vectors <ir>` | Deterministic checks, snapshots, Markdown views, Mermaid, test vectors |
| `sherpa ir freeze <ir>` · `sherpa ir bump <ir> patch\|minor\|major` | Freezes after G2; opens the next version with an impact report |
| `sherpa pack install <target> [--force]` | Copies a pack of the engine into `.sherpa/packs/` |
| `sherpa generate [<ir>] --target <target> [--plan]` | Generates code from the frozen IR files; `--plan` only lists the files and where each stands |
| `sherpa status` | Briefs, IR files, approvals, open findings, cost |

Exit codes: 0 done, 1 a check failed, 2 wrong usage, 3 a person must act, 4 the run paused (budget, provider), 5 a call was refused (redaction).

## Layout

| Path | Holds |
| --- | --- |
| `schemas/` | JSON Schemas: the four IR kinds, brief, interview, decision log, rules, configuration, finding, approval, pack, profile |
| `prompts/` | The system prompt of each model role |
| `profiles/motion/` | The `motion` profile (L1) |
| `packs/ios/` | The SwiftUI pack |
| `packs/android/` | The Jetpack Compose pack |
| `src/core/` | The library. `api.ts` is its surface; no module assumes a terminal |
| `src/cli/` | The `sherpa` command |
| `examples/notes/` | The sample app's repository: `.sherpa/` with configuration, rules, decisions, the frozen IR, strings, tokens, views, tests and approvals; `generated/ios/` and `generated/android/` written by the engine; `native/ios/NoteStore` and `native/android/notestore` written by people; `fixtures/` with the interview and the recorded answers |
| `scripts/demo-m1.sh` | The spec side end to end on a temporary copy of the sample |
| `test/` | Tests; `test/support/stand-in.ts` stands in for the models |

## License

MIT.
