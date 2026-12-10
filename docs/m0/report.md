# M0 stop report

2026-12-10. Study, backup, wipe, report; then the tree, the IR schemas, one hand-written IR of each kind, the CEL choice, the pack format, a verdict on the ladder, risks and questions. The only code is the schema-validation prototype. Work stops here until this is approved.

## What exists

| Item | Where |
| --- | --- |
| Report on the earlier implementation, with 28 questions | `docs/prior-state.md` |
| Backup of the earlier repository | `/Users/clapis/code/sherpa-backup/sherpa-before-rewrite.bundle` (outside the repository) |
| JSON Schemas of `domain`, `feature`, `port`, `composition` and shared definitions | `schemas/ir/` |
| JSON Schemas of the pack manifest and the profile manifest | `schemas/pack.schema.json`, `schemas/profile.schema.json` |
| The `motion` profile: manifest, annotation schema | `profiles/motion/` |
| Sample IRs for notes: one of each kind, a decision log, a DTCG token file | `examples/notes/.sherpa/` |
| Validation prototype: YAML to diagnostics with file, range, severity, rule ID, message | `src/core/ir/validate.ts`, `src/core/diagnostics.ts` |
| `sherpa ir check <path>... [--json]` | `src/cli/main.ts` |
| CEL conformance harness and results | `docs/m0/cel-conformance/` |
| Pack format proposal | `docs/m0/pack-format.md` |
| Engine decision log, 9 entries | `docs/decisions/` |

The wipe: `develop` was recreated as a root commit and force-pushed; `s14-gaps` was deleted on the remote; the local `main` was deleted. The remote `main` stays, because it is the default branch. No pull request or tag existed.

## How it was verified

```sh
npm install
npm run typecheck        # no output
npm test                 # 27 passed (2 files)
npm run sherpa -- ir check examples/notes/.sherpa/ir          # 4 file(s), 0 finding(s), exit 0
npm run build && node dist/cli/main.js ir check examples/notes/.sherpa/ir --json   # "diagnostics": []
```

Run on Node 25.9.0, macOS. The tests cover: the four sample IRs are valid; 16 negative cases each make the schema refuse one fault (an element without a title, a top-level element without an origin, an inference without premises, an unknown property, an action that sends nothing, a step that does two things, an error without an outcome, a requirement without a criterion, a port without an owner or an approval request, a ladder entry without reasons, a composition without an entry, and others); a finding carries the line of the fault; YAML that does not parse and a key written twice are reported; the motion manifest and annotations validate and their tokens exist; the pack schema compiles and refuses a template unit without a template.

The prototype found a real fault while the samples were written: an unquoted comma in a description, which YAML read as a second property.

The CEL numbers come from runs of the harness in `docs/m0/cel-conformance/` (commands in its README). The expressions of the sample IRs were also type-checked and evaluated with the chosen library, outside the harness.

Not verified:

- **Nothing beyond the schema.** No linker, no totality check, no CEL type-check of the samples in the repository's tests, no scenario was run. The samples were read against those rules by their author only. A reference they contain may be wrong and nothing would say so until M1.
- **DTCG.** The shape of `duration` was read in the specification's text. The shapes of `cubicBezier` and `transition` in the sample token file come from a summary of the page, not from its text.
- **CI.** There is none on the fresh `develop`.

## Repository tree

The engine's repository:

```
package.json  tsconfig.json  LICENSE  README.md
schemas/
  ir/                 common, domain, feature, port, composition
  pack.schema.json  profile.schema.json
  (M1) brief, decision-log, approval, finding, run-log, config, vectors
profiles/motion/      profile.yaml, annotation.schema.json, conformance/
packs/                (M2, M3) ios/, android/: copied into a project by `sherpa init`
src/
  core/               the library, no I/O assumptions
    diagnostics.ts
    ir/               validate (M0); model, linker, graph, projections, versioning (M1)
    cel/              (M1) environment, type-check, evaluation
    interpreter/      (M1) reference semantics, scenarios, vectors
    pipeline/         (M1) stages, state machine of a run
    gates/            (M1 to M4) G0 to G4, each a function returning pass, fail or needs-human
    store/            (M1) artifacts, hashes, approvals, findings, run log
    providers/        (M1) interface, Anthropic adapter, budgets, redaction
    agent/            (M2) the loop and its tools
    packs/            (M2) loader, units, cache
  cli/                one command per core use case, each with --json
  server/             (M4) JSON-RPC 2.0 over stdio and WebSocket, event stream
test/
examples/notes/       the sample app's repository
docs/                 prior-state.md, decisions/, m0/
```

An app's repository, as the brief lays it out, with two additions marked `+`:

```
.sherpa/
  config.yaml
  rules/  skills/
  packs/<target>/
  profiles/<id>/
  briefs/  decisions/
  ir/                 <name>.<kind>.yaml; frozen versions under ir/frozen/<id>/<version>.yaml
  tests/              scenarios and vectors, frozen with their IR
  approvals/  findings/
  runs/
  sources/            documentation snapshots
+ tokens/             design token files a profile reads (DTCG)
+ cache/              generation cache, keyed by content; not committed
generated/<target>/
native/<target>/
```

## The IR schema in one page

Every file starts with the same header: `sherpa` (format version), `kind`, `id`, `version`, `status`, `title`, `description`, `origin`, `risk`, `provides`, `requires` (each with a version range, an alias, the elements used and an interface snapshot), and the ladder's slots: `profiles` (L1), `assets` (L2), `variances`, `ladder` (justifications), with `annotations.profiles`, `annotations.assets` and `annotations.marks` (L3) available on every element.

| Kind | Contents |
| --- | --- |
| `domain` | `types` (entity, value, enum; fields; invariants in CEL), `stateMachines` (subject, states, events, transitions, ignored), `errors`, `events` |
| `feature` | `useCases` (input, output, errors, pre- and postconditions, steps: `check`, `let`, `call`, `apply`, `return`), `errors` (handling and outcome), `screens` (params; view-state: fields, derived fields, a total machine with assignments and effects; a semantic `view`), `navigation` (entries, routes, exits), `strings`, `scenarios` (scripted port answers; `send` and `expect` steps), `nonFunctional` (measurable criterion), `discretion` |
| `port` | `owner`, `approval`, `implementations` per target, `operations` (input, output, errors, pre- and postconditions, timing, threading), `errors`, `events`, `stateMachine` |
| `composition` | `app`, `features`, `entry`, `wiring` (port to consumers, scope), `navigation` between features |

The sample: `notes.domain` (Note, NoteStatus, NoteLifecycle), `notes.note-store` (port with `list` and `save`), `notes.feature` (4 use cases, 4 errors, 2 screens, 3 routes, 10 scenarios, motion on two routes), `notes.app`.

## CEL library

`@marcbachmann/cel-js` 8.0.0, pinned. `@bufbuild/cel` is the more conformant evaluator (97.6% against 88.5% on the 1,104 core tests that need no protobuf) but cannot type-check expressions, which the brief requires. Numbers, failures and guards: `docs/decisions/0005-cel-library.md`.

## Verdict on the ladder

Keep it, with four remarks.

1. **The order holds on the sample.** Storage went to L4 and the animation of a route to L1, and in both cases writing "why each higher rung failed" was short and true. The `rejected` list in the IR makes G2's check mechanical.
2. **L3 needs a sharper test.** "A mark chooses how, never what" is checkable only if the engine can show that behavior is unchanged. Proposed rule: a mark is valid when the vectors of the IR are identical with and without it. A mark that fails this is a `variance`.
3. **L1 has a cost the brief understates.** A profile needs a lowering rule in every pack before any IR may use it, so the first use of a profile is blocked on two packs. That is right for `motion` and will slow `ble`. Proposed: a profile may be marked experimental for one target, which blocks freeze for the other target only.
4. **L2 and L0 overlap on strings.** The brief lists localized strings under L2, yet a view cannot be specified or tested without its texts. In the schema the source-language texts are L0 (`strings` in the feature) and translations are an L2 asset bound by text ID. To confirm.

The count per rung in the sample: L0 everything else, L1 two routes, L2 none, L3 none, L4 one port.

## Deviations from the brief

| Deviation | Why |
| --- | --- |
| The wipe's push was run by the owner, not by the engine's author | git had no stored credentials in this session. |
| Interface snapshots in the samples are hand-written, with a hash of zeros | No linker exists in M0 (decision 0009). |
| A nested element inherits the origin of its container | Decision 0002. |
| A text has no `title` | Decision 0002. |
| The sample has four use cases and four errors, not three and two | The list needs `listNotes`. A failed load and a failed save have different outcomes, and one error has one outcome. `NotEditable` exists because `apply` must say what happens when a machine ignores an event. |
| `NotEditable` has no scenario | It cannot be reached from the feature's entry. See question 3. |
| The decision log of the sample has no schema | Its schema belongs to M1. |
| `.sherpa/tokens/` and `.sherpa/cache/` are not in the brief's layout | Token files and the generation cache need a place. |
| No Mermaid projection yet | Listed under M1 in the brief, though M0 says the schema must be representable. The schema was written so that each projection is a direct read: states and transitions, routes, steps, `requires`. |
| Node 25.9, not an LTS | It is what the machine has. `engines` says 20 or later. |
| The copyright line of `LICENSE` says "Artides" | Taken from the name of the GitHub organization. To confirm. |

## Assumptions about the brief

1. "Carry over only the report" forbids copying the old `LICENSE`, `CLAUDE.md` and CI; new ones may be written.
2. The `sherpa` package and the sample app share one repository; a real app has its own, with `.sherpa/` at its root.
3. Targets are named `ios` and `android` everywhere (`--target ios`, `generated/ios/`).
4. A feature may require several domain and port IRs; a domain requires only domains.
5. G1 to G4 need a model. The tests of the engine never call one: the provider interface has a recorded implementation for tests, and real calls happen only in runs the owner starts.
6. The role "interviewer" is the engine calling the provider, not the assistant the developer happens to use.

## Risks

- **CEL library.** One maintainer, 87 releases in 18 months, 88.5% conformance. Mitigated by the pin, the harness and a restricted subset. If it stalls, the fallback is `@bufbuild/cel` plus a checker of our own.
- **Size of an IR.** The notes feature is 830 lines of YAML for two screens. Titles and descriptions on every element make it readable and large. The context budget will be reached by features of five or six screens; the split rule must be designed in M1, not found later.
- **The view tree.** Seven node kinds cover the sample. Real screens will ask for more (images, toggles, pickers, sections, tabs), and each addition touches the schema, the interpreter and both packs.
- **Cheap implementer on views.** The bet is that a view written from a semantic tree needs little judgment. If Haiku does not converge on SwiftUI views in three attempts, more of the view moves to templates.
- **Toolchains.** Gradle is not installed and `ANDROID_HOME` is not set; M3 needs both or a Gradle wrapper in the sample.
- **Two sources for a rule.** An invariant is written in the domain and copied into each dependent's snapshot. Only the engine may write snapshots, or they drift.

## Open questions

Answers 1 to 4 change M1.

1. **Verifier as a gate.** The earlier project found model reviewers unreliable enough that none could fail a build. The brief lets the verifier fail G2 and G3. Proposed: a verifier finding blocks only with evidence that a program can re-check (a quote present in the snapshot, an element ID that exists); anything else goes to the human layer as advice. Agree?
2. **Team rules on both sides.** Do rules reach the spec author and the implementer alike, or does a rule declare its side (`spec`, `code`)? Proposed: a rule declares its side, and G2 checks only spec-side rules.
3. **Does every error need a scenario?** The brief asks for a scenario per use case and a handling per error. `NotEditable` shows an error that no scenario can reach from an entry. Options: allow a scenario to start at any screen with given parameters; or require a proof of unreachability; or accept errors without scenarios. Proposed: the first.
4. **Strings.** Source-language texts in the feature IR (L0), translations as L2 assets. Agree?
5. **Scenario quality.** Add a mutation score of scenarios to G2 as a measure (not a gate)?
6. **Read-back.** Should the human layer of G2 show each scenario as a plain sentence to confirm, instead of YAML?
7. **Time, forms, hierarchy.** Delays and countdowns, input kinds and per-field validation, nested states: core, profile, or after the skeleton?
8. **The pilot app.** Is it the target after the skeleton, and may its needs be read from its inventory?
9. **Package name and copyright holder.**
10. **CI and a `CLAUDE.md`** for the fresh repository in M1?
11. **Default branch.** `main` still holds the old initial commit and is the default.

The other questions of `docs/prior-state.md` (2, 3, 5, 7, 14 to 25) are taken as answered by the brief: the brief wins, and none of those ideas is included.

## Cost so far

No call was made through the engine, which has no provider yet. The work of this session ran in Claude Code: four subagents used about 508,000 tokens (study of the engine 138k, study of the IDE 182k, DTCG lookup 44k, CEL evaluation 144k); the main session's use is not available to it.
