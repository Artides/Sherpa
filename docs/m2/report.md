# M2 stop report

2026-12-10 · the iOS slice. Waiting for approval before M3.

**State in one line:** the notes sample is generated for iOS by Haiku 5.5 and passes G3 layers 1 and 2 with the real build, tests, native module and verifier. Layer 3 is a stub. Layer 4 is a person's approval, and none is recorded: that is yours to give.

## What exists

- **Providers by name.** The configuration names a provider, optionally one per role, with settings under `providers.<name>`. Built in: `claude-code` (the `claude` command with its own login, no API key), `anthropic` and `recorded`. `registerProvider` takes any other adapter. No adapter for local models is built.
- **The SwiftUI pack** (`packs/ios`, copied into a project by `sherpa pack install ios`): manifest, 13 templates, 5 stubs, architecture rules, 6 code rules checked by a program, the implementer's guide, a 7-item checklist for the verifier, formatter configuration, and adapter commands for format, lint, build, test and port contract.
- **Generation** (`sherpa generate --target ios`). Programs write what holds no expression: types, errors, port protocol, fake, contract, screen contracts, navigation, strings, motion tokens, package manifest and all tests. The implementer writes invariants, state machines, use cases, state holders and views, each from a stub.
- **Tests from vectors.** Template-written tests replay the frozen vectors step by step. No model role can write a test.
- **The implementer loop.** One call per unit, then a check (formatter, static rules, linter, build, tests), then a repair loop with five engine-owned tools. Three failed checks for the implementer, two for the escalation implementer, then a person. Spec gaps and test defects stop the IR.
- **Cache and lock.** Unit keys over every input, `generated/ios/sherpa.lock.json` in git, a local cache by key, header restamp on a version change, minimal-diff mode with a report of changes outside the changed element.
- **G3** (`sherpa gate run G3 <ir> --target ios`): layers 1, 2 and 4 as the brief lists them, layer 3 a stub. For a port, the hand-written module runs the generated contract calls and the engine checks the postconditions with CEL. The human layer gets a traceability report.
- **The sample**, `examples/notes`: frozen IR, 29 generated files under `generated/ios`, and `native/ios/NoteStore`, a JSON-file store that I wrote in the role of its human owner.

New in `src/`: about 1,800 lines (`src/core/generate/`, `gates/g3.ts`, `model/claude-code.ts`, `model/providers.ts`, `interpreter/samples.ts`). `src/` is 7,815 lines in all; the M1 report's "about 7,500" for M1 alone was too high. Decisions 0018 to 0023. `docs/packs.md` says how to write a pack.

## How it was verified

Node 25.9.0, macOS, Xcode 27.1, Swift 6.4, simulator iPhone 17 Pro Max with iOS 26.1, 2026-12-10.

| Command | Result |
| --- | --- |
| `npm run typecheck` | clean. It covers `src/`, not the tests |
| `npm test` | 14 files, 205 tests, all pass. No model, no Xcode: stand-ins for both |
| `./scripts/demo-m1.sh` | exit 0, now with the real iOS pack instead of a stub |
| `sherpa ir check --root examples/notes` | 4 files, 0 findings. The two `ladder/lowering` errors of M1 are gone: the pack lowers the motion profile |
| `sherpa generate --target ios` on a scratch copy, **real Haiku 5.5 through the subscription** | 10 units written in 10 calls; 1 unit (`NoteListModel.swift`) failed the first check and was repaired in one tool loop of 7 turns; then format, rules, lint, build and tests pass |
| `sherpa gate run G3 <ir> --target ios` for the three IRs on the same copy, **real build, tests and verifier** | layers 1 and 2 pass for all three; layer 3 stub; layer 4 needs a person |
| `sherpa generate --target ios --root examples/notes` after installing the result in the sample | every unit `current`, 0 model calls, real build and tests pass in place |

What the real G3 run covers:

- `notes.domain`: invariant vectors on both sides of each limit and every state and event of the machine.
- `notes.feature`: 11 scenario tests, comparing state, fields, derived values, visible and enabled nodes, port calls and the navigation stack after every step.
- `notes.note-store`: 17 contract calls on the real `JSONFileNoteStore` in the simulator, each checked against the postconditions of the IR.
- Verifier: 26 calls, one statement against one file each. No finding in the last run.

What the tests prove, by file:

- `generate`: template language; tool-output parsers; programs first; one unit per call with its slice and never a test; same key gives same bytes from files and from cache with no call; an IR change regenerates only affected units; minimal-diff flag; five static refusals before any build; the write tool refuses tests, program-written files, `native/`, the IR and other IRs' units; repair through tools; 3 + 2 attempts then a person with nothing recorded as generated; test defect; spec gap at first writing and in repair; only frozen IRs; missing simulator setting; removal of files of gone units; `pack install`.
- `g3`: every layer has a negative test. Layer 1: not frozen, stub, hand edit, stale version, build failure, test failure, scenario test that did not run, contract broken, observation missing, module missing. Layer 2: a finding with a real quote blocks, with an invented quote it is advice. Layer 3 says it is a stub. Layer 4: approval bound to code and native module; no approval while a lower layer fails.
- `providers`: the `claude-code` adapter with an injected process (arguments, schema, tool emulation, limits, refusal), the registry, invariant vectors, contract cases and observations.

**What real models found, all three in my own work:**

1. **Slice bug.** Haiku reported a spec gap: `saveNew` passes no title to `createNote`. The IR was right; my engine dropped every field named `title` from the slice. Fixed: slices are the IR as written.
2. **Template bug.** Haiku reported a second gap: the generated event enum gave `saveTapped` a `note` parameter. An event without parameters picked up the screen's. Fixed in the template language: a block's subject is looked up in the current item only.
3. **Pack guide.** The verifier blocked three use cases, with quotes the engine found in the files: an error other than the port's could escape. It was right; my guide had told the implementer to write it that way. Fixed in the pack: ports and use cases use typed throws, so the compiler enforces it.

In both gap cases the implementer stopped and asked instead of guessing, as the brief requires.

**Not verified:**

- **No person has approved G3.** I did not record an approval in anyone's name.
- **The spec side of the sample is still the stand-in's.** Its IR files were frozen with the recorded answers and the fixture approvals of "sample developer". The one real run of G1 and G2 (before M2's fix of the trace prompt) ended with G2 on `notes.domain` blocked by the verifier on rule TR-2 for `InvalidNote`; nobody has answered that finding.
- **The escalation implementer (Sonnet 5.5) never ran for real**, nor did a real run reach three failed checks, a test-defect report or a repair-time gap. Those paths are covered by stand-ins only.
- **G3 itself ran on a scratch copy**, not in `examples/notes`. The copy has the same IR, pack and generated files; in place I ran generation's check (build and tests), not the verifier again.
- **Nothing was looked at on a screen.** There is no app shell; the views compile and the verifier read them, but no UI test or human saw them. Motion is unchecked.
- **The `anthropic` adapter** is still never executed.

## Deviations from the brief

- **No CEL translator; state holders are model-written.** The M0 pack proposal had templates write them. See decision 0019. Generated logic is as right as the scenarios are thorough.
- **"No public symbol lacks an IR origin"** is checked as "every public declaration is one the stub declares", and the stub comes from the IR by template.
- **Static analysis** is the compiler in Swift 6 mode plus the pack's patterns and import rules. No separate analyzer.
- **Tool use with `claude-code`** is emulated through structured output, one tool per call, the conversation resent each turn. No prompt caching.
- **The first failed check is not counted as an attempt**; the three attempts are failed checks inside the repair loop.
- **The minimal-diff check reports, it does not fail.**
- **One target in the sample.** `targets: [ios]`; Android returns at M3.
- **Composition IR and app shell** are deferred to M4.
- **`sherpa pack install`** exists though the brief does not list it; a project needs a way to get a pack.

## Cost

Engine API cost: 0 $. All model calls went through the Claude Code subscription.

| Run | Calls | Tokens out | API-equivalent |
| --- | --- | --- | --- |
| Last generation (10 units and one repair loop) | 17 | 65,301 | 0.073 $ |
| Last G3, three IRs (verifier) | 26 | 12,823 | 0.014 $ |
| M1's real G1 and G2 run | 36 | not kept | 0.010 $ |

Three earlier generation runs and one G3 run of the same size were made while fixing the three defects above; their logs went with the scratch copies. My estimate for everything in M2 is under 0.40 $ API-equivalent. Wall time of the last generation: about 4.5 minutes of model time plus builds.

## Open questions

1. **G3 approval.** Do you review and approve the three IRs of the sample (commands below), or should the sample stay without a G3 approval as a matter of principle?
2. **Spec side with real models.** Should I run interview-to-freeze on the sample with real models before M3, answering the verifier's findings as author, so that the frozen IR is no longer the stand-in's? It is the largest unverified part.
3. **Scenario thoroughness.** With models writing all logic, a branch no scenario reaches is unchecked. Add mutation testing of scenarios to G2 at M3, or leave it?
4. **Local models.** Which server should the first non-Claude adapter speak (an OpenAI-compatible HTTP endpoint is the usual choice)?
5. **Android toolchain.** M3 needs Gradle, which is not installed. Install it, or should the generated project carry a wrapper?
6. **Still open from M0 and M1:** package name, copyright holder, CI, Node 25.9 not being an LTS, whether `.sherpa/runs` belongs in git.

To approve G3 on the sample (needs Xcode, the simulator and the `claude` login; each command runs the gate again first):

```sh
npm run sherpa -- approve G3 notes.domain --target ios --by "<your name>" --root examples/notes
npm run sherpa -- approve G3 notes.note-store --target ios --by "<your name>" --root examples/notes
npm run sherpa -- approve G3 notes.feature --target ios --by "<your name>" --root examples/notes
```

The traceability reports to review with are in `examples/notes/.sherpa/reports/`.
