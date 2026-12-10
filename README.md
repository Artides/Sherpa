# sherpa

A headless engine for spec-driven development of native mobile apps. It turns a developer interview into a versioned intermediate representation (IR), and the IR into SwiftUI and Jetpack Compose code, through gates that programs enforce.

This is a restart from zero. Milestones M0 and M1 are in the repository: the spec side. An interview becomes a brief, the brief passes gate G1, a model writes the IR files, each passes gate G2 and is frozen with its scenarios and test vectors, and every IR has a Markdown view with Mermaid diagrams. Nothing generates code yet (M2, M3).

- `docs/m1/report.md`: what M1 contains, how it was verified, what is open.
- `docs/m0/report.md`: the IR schema and the choices behind it.
- `docs/decisions/`: one entry per choice that is not obvious.
- `docs/prior-state.md`: the earlier implementation, kept outside this repository.

## Try it

Node.js 20 or later. No command below calls a model.

```sh
npm install
npm test                 # 162 tests
npm run typecheck
./scripts/demo-m1.sh     # the notes sample, from the interview to four frozen IR files, on a temporary copy
npm run sherpa -- ir graph notes.domain --root examples/notes
npm run sherpa -- ir check --root examples/notes
```

The last command reports two `ladder/lowering` errors: the sample uses the motion profile and no platform pack exists yet (see `docs/decisions/0017-m1-limits.md`).

With `provider: anthropic` in `.sherpa/config.yaml` and credentials in the environment, the same commands call the models the configuration pins. With `SHERPA_RECORDING=<file>` they replay recorded answers instead.

## Commands

Every command takes `--root <dir>` (the repository that holds `.sherpa/`) and `--json`.

| Command | Does |
| --- | --- |
| `sherpa interview <brief> [--request <text>] [--fixture <file>]` | Asks one question at a time, then writes the brief |
| `sherpa gate run G1 <brief>` · `sherpa gate run G2 <ir>` | Runs the layers of a gate up to the first that does not pass |
| `sherpa approve <gate> <artifact> --by <who>` | Records the approval of a person, bound to what they were shown |
| `sherpa finding list\|accept\|reject\|uphold\|dismiss` | The author answers a reviewer's finding; after two rounds a person decides |
| `sherpa question close <brief> <id> --by <who> [--answer <text>]` | Closes an open question with an answer or its default |
| `sherpa decision add <log> <text>` | Appends to a decision log |
| `sherpa ir write <brief>` | The IR writer, from a brief that passed G1 |
| `sherpa ir check` · `link` · `view` · `graph [ir]` · `vectors <ir>` | Deterministic checks, snapshots, Markdown views, Mermaid, test vectors |
| `sherpa ir freeze <ir>` · `sherpa ir bump <ir> patch\|minor\|major` | Freezes after G2; opens the next version with an impact report |
| `sherpa status` | Briefs, IR files, approvals, open findings, cost |

Exit codes: 0 done, 1 a check failed, 2 wrong usage, 3 a person must act, 4 the run paused (budget, provider), 5 a call was refused (redaction).

## Layout

| Path | Holds |
| --- | --- |
| `schemas/` | JSON Schemas: the four IR kinds, brief, interview, decision log, rules, configuration, finding, approval, pack, profile |
| `prompts/` | The system prompt of each model role |
| `profiles/motion/` | The `motion` profile (L1) |
| `src/core/` | The library. `api.ts` is its surface; no module assumes a terminal |
| `src/cli/` | The `sherpa` command |
| `examples/notes/` | The sample app's repository: `.sherpa/` with configuration, rules, decisions, IR, strings, tokens, views; `fixtures/` with the interview and the recorded answers |
| `scripts/demo-m1.sh` | The spec side end to end on a temporary copy of the sample |
| `test/` | Tests; `test/support/stand-in.ts` stands in for the models |

## License

MIT.
