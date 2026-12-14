# M14: study before code

2026-12-12 · plan `docs/review/3-piano-rivisto.md` §5.2 and §M14, brief `docs/review/6-spec-brief.md` ("Hooks", the failure table) · stream E of `docs/parallel.md`, decisions 0100–0109. M14 runs here before M12 and M13, in parallel with them; what M12 and M13 own (the ladder, `platform-only` in a Change) is only pointed at.

[V] what I verified in the code; [P] what I propose.

## 1. Where each part of M14 touches the code

### 1.1 View tests in the packs, on the accessibility tree

- [V] Views are model units (`packs/ios/pack.yaml:50`, `packs/android/pack.yaml`, unit `screenView`); they are compiled, never run (0029, "Limits"). The scenario tests compare what the **state holder** says is visible (`visible`, `StepRecord` at `src/core/interpreter/run.ts:17-18`, computed by `visibleNodes` at `run.ts:424`), not what the view shows. The generated views already tag every node with its IR ID (`accessibilityIdentifier(NoteListNode.busy.rawValue)` in `examples/notes/generated/ios/Sources/NotesFeature/NoteListView.swift:20`; `testTag` on Android).
- [P] **The expected tree is computed by the engine.** `src/core/interpreter/views.ts`: for each step of each scenario, the accessibility tree of the screen on top, in reading order: one entry per visible node instance (`id`, `item` key under a list, `kind`, `role`, `label` in the source language with its arguments filled, `enabled`). The interpreter gets an observer (a new optional constructor argument, `run.ts:70-76`), so `vectors.json` and `walks.json` do not change: the stored oracles of 0050 keep their bytes.
- [P] **The comparison is the engine's, as parity is (0029).** A pack's view test prints one line per step, `SHERPA-VIEW {suite, scenario, step, tree}`, and the engine compares it with the expected tree: `view/missing` (a node that should be there is not: a hidden button, a missing node), `view/extra` (one that should not be is), `view/label`, `view/order`, `view/enabled`. These are the five seeded defects of the plan's acceptance; each has its rule.
- [P] **In the packs:** a data unit `viewVectors` (`Tests/{Module}Tests/views.json`, the expected trees) and a template unit `viewTests` (`ViewTests.swift`, `ViewTests.kt`), both `test: true`, both under `when: viewTests`. G3 (`src/core/gates/g3.ts:142`, after `implementer.check`) reads the `SHERPA-VIEW` lines from the test output (`implement.ts:208` already returns it) and fails on any difference, and on a step with no line (`view/unobserved`).
- [V] Changing a template that exists changes every key of the sample's template units (`plan.ts:213`: the key hashes the template's source and the pack version), and changing `skills/implementer.md` changes the implementer key of every model unit (`plan.ts:253-262`). [P] So nothing that exists is changed: new files only, new units only under `when:`, and a new guide `skills/hooks.md` given to the implementer only for a screen with hooks (the pattern of `wire.md`, `plan.ts:202-203`). The sample's plan, lock and G3 hashes stay as they are (question 2).

### 1.2 Optional ports (hooks with a contract)

- [V] A port must name a module for every target (`checks.ts:253-255`, `port/implementation`) and is high risk (`checks.ts:259-261`, `risk/port`). G3 fails a port whose module is missing (`g3.ts:153`, `contract/module`) and runs the contract on the module (`g3.ts:148-181`).
- [P] `optional: true` on a port (schema, additive). Each operation whose output is not `unit` declares `default: {returns: <CEL>}` or `default: {fails: <error>}`: what the generated default answers. A program checks it: the value conforms to the output type and holds the postconditions, the error is one the operation may end with (`port/optional-default`). An optional port needs no module on a target (`port/implementation` skips it); the pack generates `Default{Port}` there (`when: optional`).
- [P] G3 on a target with no module: no `contract/module`; the contract cases are checked by the engine on the default's answers (`checkObservation`, `src/core/interpreter/samples.ts:206`), and the packet says `contract: {default: true}`. "Contract cases on both targets, or default on one."
- [P] **Risk class (D-15 b).** An optional port is high risk only when its reasons include a sensitive class (personal data, concurrency, security, and the project's `risk.high` classes other than the port ones); otherwise any level is accepted and no risk review runs. A non-optional port stays high (`risk/port`).

### 1.3 Neutral hooks

- [P] A new element kind on a feature, `hooks` (schema, additive): `id`, `title`, `description`, `at`, `purpose`, `reason`. `at` is a closed, neutral vocabulary: `{screen, node}` (a node of the screen's view, by ID) or `{screen, on}` with `on` one of `appear`, `disappear`, `foreground`, `background`. `purpose` is one of `visual`, `animation`, `accessibility`, `performance`; `reason` says why the IR cannot say it. Checks: `hook/at` (the screen or node does not exist), plus the element checks every element has (unique IDs).
- [P] **In the packs:** a template unit `hooks` (`Hooks.swift`, `Hooks.kt`, `when: hasHooks`): a registry with one empty default per hook, taking a neutral context (the hook, the screen, the node, the moment), never the screen's model. The screen's slice gets the hooks attached to it (only when there are some, so no key of the sample moves), and `skills/hooks.md` says how a view calls them. A pack section `hooks`: where bodies live (`native/{target}/hooks/{Module}/`), the import allowlist and the patterns that reach the state holder.
- [P] **In G3, before any tool runs:** every body file under the hooks folder of the IR must be a declared hook (`hook/undeclared`: the plan's "body with no declaration → G3 fails"); its imports must be on the pack's allowlist (`hook/import`); it must not reach the state holder (`hook/state`). After the tests: when bodies exist and the pack has `testHooks`, the tests run a second time with the bodies, and the `SHERPA-OBSERVED` and `SHERPA-VIEW` lines of the two runs must be identical (`hook/observation`); with bodies and no `testHooks` command, `hook/adapter`. The folder's hash enters the code hash of G3, as a port's module does (`g3.ts:56-60`, `183`).
- [P] **`l0/platform-name` on hook declarations** (`checks.ts:805-813`). Text fields are already scanned (`l0Strings`, `checks.ts:793`). Added: a hook's ID is split into its words and each word is compared, ignoring case, with the platform words (`swiftui`, `uikit`, `compose`, `android`, …) and the packs' `names`; `l0Strings` skips nothing under `hooks`.

### 1.4 What M14 does not build here

- The pilot's "refresh on resume as an optional port" is in `examples/steps`, stream C (M10). The schema and checks here are what it needs; the port file is theirs.
- `platform-only` as an outcome of a Change (M13) and the hook as rung 1 of the ladder (M12) point at `hooks`; they are not built here.
- G3 by policy (D-12) needs view tests and is M15.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M14 changes |
|---|---|---|
| 0029 G4 | Views are compiled and read, not run | View tests run the views and compare their accessibility tree with the engine's; G3 fails on a difference |
| 0050 stored oracles | Vectors and walks are stored and checked at G3 and G4 | The expected trees are not a stored oracle: they are a data unit computed at plan time, under the lock like every unit (question 5) |
| 0024 packs say how they are read | `read` and `adapter` per pack | New pack sections `hooks` (folder, allowlist, state-holder patterns) and the adapter command `testHooks` |
| 0019/0020 what models write; the key | The implementer's slice and guide are inputs of a model unit | A screen with hooks gets them in its slice and `skills/hooks.md` in its inputs; a screen without hooks keeps its key |
| Port rules (M2, `checks.ts:253-261`) | Every port has a module per target and is high risk | An optional port may lack a module (its default stands in) and has its own risk class (D-15 b) |
| 0057 P6 | A port is an exception reason | Unchanged: an optional port is still a port for the policy (question 6) |
| Plan §M14 | "a new version of the IR schema" and "the pack versions change" | `docs/parallel.md` asks for additive schema changes and no regeneration of the sample: the version stays 0.1 and the packs stay 0.1.0 in this branch (questions 1 and 2) |

## 3. Questions whose answers change the work

1. **The IR schema's version.** The plan wants a new version; `docs/parallel.md` wants additive changes. [Recommended] Keep 0.1 with optional fields in this branch; the integrator bumps once for all streams' schema changes. *An answer for a bump now* changes `sherpa: "0.1"` in every IR file and the `$id`s, and makes every frozen file of the sample a new version.
2. **View tests on for every feature, and the pack versions.** [Recommended] Opt-in here (`viewTests: true` in the configuration), packs stay 0.1.0, so the sample does not move; at integration the integrator turns them on for the sample, bumps both packs to 0.2.0, regenerates the template and data units (no model call) and revalidates the model units (a build, M6a). *Turned on now:* the sample's lock and its G3 approvals change, which this stream may not regenerate.
3. **How a pack reads the accessibility tree.** iOS has no first-party API for it in a unit test. [Recommended] Host the view in a `UIHostingController` on the simulator and walk its accessibility elements (no new dependency); Android: a Compose test rule under Robolectric (two test dependencies on the allowlist). Both templates are written and **not run** here (no build in this stream); the native measure of the plan's acceptance (≥ 4 of 5 seeded defects) is the integrator's. *Alternative:* XCUITest on the host app; slower, and needs the host (0041) in the gate.
4. **Where hook bodies are compiled.** [Recommended] Under `native/<target>/hooks/<Module>/`, in a target the pack adds to the generated package only when bodies exist, installed by the host app at launch; the default is the generated registry. Not built here (it needs a build). *Alternative:* in the host app only; then G3 cannot run the tests with the bodies and "identical observations" holds only at G4 on the host.
5. **The expected trees as a stored oracle (0050).** [Recommended] No: they are derived from the frozen IR and the catalog, written as a data unit and locked; drift catches an edit. *Stored:* `views.json` beside `vectors.json`, `oracle/edited` on it, and an oracle version.
6. **P6 and optional ports.** [Recommended] An optional port stays a policy exception, as every port, until G0 measures the D-15 classification rule. *Not an exception:* the policy may attest an optional port that is not high risk.
7. **The sensitive classes of D-15.** [Recommended] Personal data, concurrency, security, plus the project's `risk.high` classes except `native-port` and `l4-port`. *Another list* only changes one constant.

## 4. What it costs and how long

No model call: everything here is program and templates, tested with the stand-in and the fake tools of `test/support/code-side.ts`. The plan's $5–10 is for the native measure of the view tests and a G0 case for D-15, both the integrator's.

## 5. Order of work

1. Tests first for the negative tests of §M14: a neutral hook that hides a button is refused by the view tests; an import outside the allowlist and an access to the state holder are refused; a body with no declaration fails G3; a platform name in a hook declaration is `l0/platform-name`. Then the five seeded view defects, one rule each.
2. Schemas (hooks, `optional`, `default`, pack `hooks`, config `viewTests`), checks, the expected trees, the comparator.
3. Pack units and templates, G3.
4. Decisions 0100–0104, report in the final hand-off.

**Built on the recommendations, 2026-12-12** (no answer yet; no question blocked): schema 0.1 with optional fields; view tests opt-in, packs at 0.1.0, the sample unchanged; iOS views read through `UIHostingController`, Android through Robolectric, both templates written and not run; hook bodies under `native/<target>/hooks/<Module>/`, run by the pack's `testHooks`, their wiring into the build not built; expected trees as a locked data unit, not a stored oracle; an optional port still a P6 exception; the D-15 classes as listed. Decisions 0100–0102. An answer other than the recommendation changes only what its question says.
