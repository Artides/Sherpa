# M17: library delivery — study before code

2026-12-13 · lead architect · worktree `sherpa-integration`, branch `integration`. This study was written for M16 and moved here when the owner narrowed M16 to the app: "Let the plan leave the door open for the library implementation. But the MVP should just allow the app implementation." It starts from M16's design (`docs/m16/study-m16.md`) and relies on the open door M16 builds (M16 §3.9). Section references without "M16" are to this study. Decisions: 0150–0159; the answer to its one question is already recorded in 0140 (question 11).

[V] marks what I verified in the code. [P] marks what I propose.

## 0. In one paragraph

For each target, the interview asks whether the product is an **app** to publish or a **library** for an app someone already has. The brief records the answer, G1 approves it, and the config's `delivery` takes its default from the brief. Both forms are deliveries of one pack capability, `deliver`, which M16 already shapes with the form `app`. A library delivers:
- a declared public surface, derived from the composition and checked against the built code;
- a semantic version computed from the IR's own version levels;
- a pack-declared registry form (a Swift package tag or an XCFramework; an AAR with POM on Maven);
- a wiring entry, a guide and the derived declarations the consuming app must carry.

In place of G4's `project` layer, a library is checked by a generated, never-shipped **consumer app** that uses only the public surface. It is published through G5's library variant, on M16's signed record.

## 1. Where the milestone sits, and why

- **M17, after M15** [P]. The MVP is M16 plus M15: an app from brief to signed package, driven from the IDE. The library is the first milestone after the MVP. It needs nothing from M11 or M13, so it can also run in parallel with them once M16 is merged. It must not delay M15.
- **Depends on** M16's `deliver`, `deliveryOf`, the release record with its open `targets.<t>` map, the generic G5 layers, the `make{App}` entry and `appFacts` (M16 §3.9). With those in place, M17 changes no frozen file, no app unit's key and no layer name the app tests assert.
- **Coordination.** M17 is one pack bump (0.3.0 → 0.4.0) with the schema, prompt and case changes in one merge, so G0 is re-accepted once (§3.1). The notes sample is regenerated with no model call. Its keys move only by the pack version, so model units are revalidated by a build, not regenerated: the library's `skills/library.md` is given only in library delivery.

## 2. What M16 must already have done (the open door)

M16 §3.9, items 1–8. If any is missing when M17 starts, M17 does it first and says so in its report.

## 3. The design

### 3.1 Who chooses the delivery, and when

- [V] Today the brief has no targets and no delivery (`schemas/brief.schema.json`: `sherpa: "0.1"`, `additionalProperties: false`). The interviewer prompt speaks of "one feature of a mobile app" and lists six things a brief needs (`prompts/interviewer.md`). The interviewer's G0 role group holds `interviewer.md` and `brief-writer.md` (`src/core/eval/run.ts:90`). Recordings answer a call by its label, not by its prompt (`src/core/model/scripted.ts:55`), so a prompt change leaves the notes recording valid.
- [P] **The brief.** A new optional section, `delivery: [{target, form: app | library, turns}]`, has one entry per target and cites the developer's turns as every statement does. A developer who cannot answer yet gets an open question with `closesAt: G1` and the default `app`. The section is additive at the brief's version 0.1.
- [P] **The interview.**
  - `interviewer.md` gains one bullet among the six: how each platform's code is delivered, as an app to publish or as a library for an app the developer already has. The question uses 0081's options and default; the default is an app.
  - `brief-writer.md` says how to write `delivery`.
  - The read-back covers it like any other answer.
- [P] **G1.**
  - `brief/delivery`, by program: every target of the config has an entry, and each entry cites a developer turn.
  - `delivery/unsupported`: the target's pack does not offer that form.
  - Each entry goes to the trace verifier as a statement (`g1.trace`), so an invented choice becomes a finding.
  - The packet says it in words ("on iOS, a library for an app you already have; on Android, an app to publish"), and the G1 approval covers it.
- [P] **The config.** `delivery: {<target>: app | library}` is optional. Without it, the brief's value applies; without a brief entry, the default is `app`, so the notes sample does not change. A config value that differs from the approved brief is `delivery/mismatch`, an error at `ir check`, at `generate` and at G4. The config is unsigned, so it cannot override a choice approved at G1. A new choice means a new brief version, through G1. The composition's brief is its `origin`.
- [P] **G0 and the fingerprint** [V on `src/core/eval/run.ts:90,116`]. M17 cannot avoid one full G0 re-acceptance:
  - the interviewer and brief-writer prompts change, which alters the `prompts` group and the interviewer's role group, so the interviewer (and its brief writer) is blocked;
  - the brief, config and pack schemas change, and the `schemas` group blocks every role (`SHARED.schemas: "all"`);
  - `deliver.library` and `skills/library.md` change the `packs` group, which blocks the implementer, the escalation implementer and the verifier;
  - `notes-interview-vague` gains a label `delivery` with floor 1 (each target either settled by a cited turn or left open with the default `app`), and its scripted developer gains one more `{default: true}`, which alters the `cases` group. The `interview` kind's scorer (`run.ts:400-430`) gains the label.

  Landing the schema slots early in M16 would not spare this, because the prompts and the packs change here anyway. That is why M16 adds no key (M16 §3.9 items 3–4). Estimate: one re-acceptance, $1.5–3, plus about $0.3–0.6 of interview runs.

### 3.2 The library delivery

- [P] **The public surface: derived, declared and checked.** In library delivery the composition is the library. The engine computes its surface:
  - the composition's root and its root view;
  - one public wiring entry, `make{App}(environment, overrides)`, which is M16 §3.4's app entry turned into a function;
  - `SherpaEnvironment`, with a public initializer;
  - each wired port's protocol, contract and `Default{Port}`, and the factories of the modules the library ships;
  - the domain types those signatures use.

  The surface is written as a data unit, `api.json`: element IDs with their interface snapshots, reusing `snapshotOf` (`src/core/ir/link.ts:41`). Everything else is not part of the contract, and each pack hides it its own way: Swift `package` access in the templates; on Kotlin, a generated `@RequiresOptIn` annotation, because `internal` does not cross Gradle modules. The implementer gets the guide `skills/library.md` only in library delivery, following the pattern of `wire.md` (`plan.ts:207-208`), so the app sample's keys do not move.

  *Correction (M17 build, 0152):* lowering access in the shared templates changes the key of every unit of the app sample, which §10 stops on. The surface is hidden at the packaging boundary instead, with no template of a module changed: on iOS the library's one product is a wrapper module that re-exports the surface's modules (`@_exported import`), and features are targets no product names; on Android the library depends on the surface's modules with `api` and reaches features only through the composition. G3 reads only what the library exposes (the surface's modules, the library's own units and the modules people own), and a module people own keeps its implementation types internal, its factory public. With no access lowering, `skills/library.md` has nothing to say and is not written. Measured: a consumer can still reach a feature module's public types on both targets, so the boundary is the surface's contract and not a compile error; whether to lower access in library delivery only is brought to the owner (0158).
- [P] **The semantic version comes from the IR's own classification.** `checkVersion` already keeps each IR's version level honest (`src/core/ir/version.ts:27-66`) [V]. A patch needs identical vectors, a minor keeps every provided element's snapshot, and anything else is a major. Since the last published version of the record, the library's minimum level is the highest of:
  - `levelBetween(published, current)` over the IRs in the composition's closure;
  - the surface's own diff: a removed or changed `api.json` element is major, an added one is minor.

  `release/semver` refuses a cut below that level. One version covers both targets, which keeps them in parity.
- [P] **The registry form is declared by the pack**, under `deliver.library.forms`.
  - iOS has two forms:
    - `spm`: a tagged source package whose `Package.swift` exposes only the surface's modules;
    - `xcframework`: a binary built with `BUILD_LIBRARY_FOR_DISTRIBUTION`, zipped with a checksum.
    The default is `spm`; `targets.ios.libraryForm` is a `project`-scope setting.
  - Android has `maven`: an AAR built with `maven-publish`, a POM (name, licence and SCM URL as `project` settings), sources and javadoc jars, `consumer-rules.pro`, and the AAR's own `AndroidManifest.xml`.
  - The record carries, per target:
    - `coordinates`: Maven `group:artifact`, or the Swift package name or registry scope;
    - `registry`: a URL.
    Both are `identity` fields. Registry tokens, the Maven signing key and its passphrase are `secret` references.
- [P] **Ports in a library: what the consuming app gets.**
  - The modules people own in `native/<target>/` ship inside the library with their factories (M16 §3.4), and `make{App}` wires them all.
  - A consumer may replace any port through `overrides`. The contract ships as a test kit (`{Port}Contract.observe` is already `public` in `packs/ios/templates/Contract.swift.tpl:15`), so the consumer can run it on its own implementation.
  - A port the library leaves for the consumer to implement is question 11.
  - Each target gets a generated `INTEGRATION.md`, a data unit made from `appFacts`. It lists the factories and the environment, each capability the consuming app must declare with its purpose text in every language, the privacy categories, the minimum platform, and how runtime access is requested.
- [P] **How the derived declarations reach the consumer.**
  - Android: the AAR's manifest declares the `uses-permission` and `uses-feature` entries derived from the ports, and the consumer's manifest merge brings them in. The consumer check's `declared` step reads the merged manifest to prove it.
  - iOS: a library cannot carry `Info.plist` usage descriptions. They reach the app only through the guide and a generated `Sherpa-InfoPlist.xcconfig` fragment the consumer includes. The privacy manifest ships as a resource of the package, or inside each framework of the XCFramework. A static library's manifest does not reach the app, so which form does is a measurement (§8 step 1).
- [P] **The consumer check: G4 layer 5 `consumer`.** It runs for library delivery only, and is reproducible with no secret. The pack writes, from templates, a small app under `generated/<target>/Consumer/`. It is never shipped and is not part of the library product.
  - It depends on the library **as an outsider would**, through its packaged form. On iOS that is a path dependency on the package product, or the XCFramework. On Android it is the AAR and POM staged into a local repository at `{work}/m2`, never the sources.
  - It follows `INTEGRATION.md`: the xcconfig fragment and the factories.
  - It wires `make{App}` with every factory, and overrides one port with a consumer stub that passes its contract.

  Three checks follow:
  1. `library/consumer-build`: it builds, so any use of something outside the surface fails to compile. *Correction (0158):* measured, it does not fail: a consumer can reach a feature's public types on both targets; the generated consumer uses the surface alone, and the rest is outside the contract.
  2. `declared`, on the consumer's product: every derived capability and privacy category is present (`library/undeclared`), and nothing that no port explains arrives through the library (`library/extra`).
  3. `library/override`: the stub's contract run passes.

  The consumer app is also the sample for the wiring guide. It compiles at every G4, so the guide cannot go stale.
- [P] **What a library does not get:** no icon, launch look, store floors or G4 `project` layer. `app.icon` and `app.launch` are ignored, with a note.

### 3.3 The library's variants of M16's gates and CLI (M16 §3.5, §3.6)

- **G3 of a library composition.** `buildLibrary`, plus `library/surface`. The pack's existing `read.public` (`packs/ios/pack.yaml:96`) finds the public declarations in the library's sources, and the engine compares them with `api.json` (§3.2). A public declaration outside the surface is `library/extra-public`; a surface element with no declaration is `library/missing-public`.
- **G4, layer 5 `consumer`**, in place of `project` (§3.2).
- **G5, library variant.**
  - `record`: the coordinates are present and `release/semver` holds.
  - `floors`, here the registry's: the pack's dated registry rules (for example, Maven Central's signed artifacts with sources and javadoc jars; a semver tag for a Swift package).
  - `local`: the registry credential references resolve, and the signing key is present.
  - `package`: a source archive and the tag to push, a zipped XCFramework with its checksum, or an AAR with POM, sources and signature.
  - `online`: the coordinates are free and the version is not yet published.
  - The approval packet also says what the consumer must declare.
  
  The upload itself is out of scope, as it is for apps.
- **CLI.**
  - `release cut <composition>` with no `--version` proposes the semver minimum, and refuses a version below it.
  - `target link ios --set coordinates=…` and `--set registry=…` set identity fields.
  - `target secret android registryToken --prompt` records a registry credential.
  - `status` and `target show` give each target's delivery and its source (`brief`, `config` or `default`), so the IDE sees it over RPC without a new method.

## 4. Conflicts with recorded decisions

| Decision or text | What it says | What M17 changes |
|---|---|---|
| 0140 question 1 | The app only in M16; the library later, through the open door | Builds the library as a first-class form |
| 0019, 0081 (interview), brief schema | A brief has no delivery | An optional `delivery` section, asked with options and a default, traced at G1 |
| 0028 "whoever hosts the app creates the modules" | Hosts wire | In a library, the consumer calls one generated `make{App}`; in an app, the entry does |
| IR versions (`version.ts`) | A level per IR | Also the minimum semver of a published library (`release/semver`) |

## 5. Test-suite impact

| File:line | What changes | Why |
|---|---|---|
| `schemas/brief.schema.json`, `test/questions.test.ts`, `test/gates.test.ts` (G1), `test/flow.test.ts` | The notes brief with no `delivery` still passes G1 (defaults to `app`). New: `brief/delivery` for a missing target or an uncited entry; `delivery/unsupported`; an invented delivery found by the trace verifier with a stand-in answer; the packet's sentence | §3.1 |
| `test/eval.test.ts` (kind `interview`), `evals/cases/notes-interview-vague.yaml` | The `delivery` label is scored by program; the case gains its answer and floor | G0 case (§3.1) |
| `test/g0-groups.test.ts` | Holds: no new prompt file, and both prompts already belong to the interviewer role | Role table (`run.ts:90`) |
| `examples/notes/fixtures/recording.yaml` | Unchanged: answers match by label, and the brief without `delivery` stays valid | `scripted.ts:55` |
| `test/model.test.ts:89` neighbours | `delivery/mismatch` when the config differs from the brief | §3.1 |
| `test/server.test.ts` (`status`) | `status.targets.<t>.delivery` with its source | IDE over RPC |
| `test/support/code-side.ts` | Also `buildLibrary`, `stage`, `buildConsumer` and a library `declared`, with override hooks to seed `library/undeclared` and `library/extra` | Consumer check |
| New `library.test.ts` on `test/fixtures/library/` | `api.json` derived; `library/extra-public` and `library/missing-public`; `release/semver` (a major change cut as a minor is refused); `library/consumer-build`; `library/undeclared`; `library/override`; `INTEGRATION.md` lists every capability; the G5 library variant up to `needs-human`; registry secrets never in argv | §3.10 |

## 6. Plan and decision assertions that become simpler or more canonical

| Assertion | Today | After |
|---|---|---|
| 0041's "the generated code is libraries" and README "The sample as an app" | Libraries, implicitly, with no contract for outsiders | **Canonical**: a library is a declared delivery with a surface, a semver and a consumer check; an app is the other delivery |
| Embedding in an existing app (0041's brownfield case) | A host written by hand, outside every gate | **Gated**: the consumer app is generated and compiled at G4, and the wiring guide is proved by it |
| The opt-out of 0140 question 1 | A config key | **Intent** in the brief, approved at G1 |

**A fixture for library delivery.** `examples/notes` stays an app, and so does the pilot, whose permissions are part of the app story. A third committed sample is not worth its upkeep. Instead, `test/fixtures/library/` holds the notes brief with `delivery: library` on both targets (a recorded interview turn) and a `libraryCopy()` helper that builds it over a notes copy. It is measured once on a copy with real Xcode and Gradle (§8 step 1).

## 7. Questions for the owner

1. **May a library leave a port for the consuming app to implement?** *Answered (0140, question 11): no.* [Recommended, chosen] every port ships its module and factory, as in an app, and the consumer may still override any port through `overrides`, with the contract test kit. Then all L4 code in a published library has a port owner's G2 and G3, and a risk review. *Alternative:* `implementations.<target>: {by: consumer}` for library delivery only. The library ships no module for that port, and G3 checks the contract only on the consumer app's stub. The G5 packet would then say "implemented by the consuming app, not checked by Sherpa". This is more flexible for SDK-style libraries, but no risk review covers the real implementation. Changes: one IR field, `port/implementation`, and the consumer template.

No other question is the owner's. Decided here: one library version for both targets; `spm` as the default iOS form; `delivery/mismatch` as an error; no third committed sample.

## 8. Order of work

1. **Measurements first**, on copies, when Xcode is free:
   - Library, on the fixture's copy:
     - the consumer app built against the `spm` product and against an XCFramework;
     - which of the two makes the library's privacy manifest appear in the consumer app's privacy report;
     - the AAR staged in `{work}/m2`, with its permissions in the consumer's merged manifest;
     - a Kotlin `@RequiresOptIn` boundary refusing an outsider's use.
2. **Tests first, the negatives**:
   - `brief/delivery`, `delivery/unsupported`, `delivery/mismatch`;
   - `library/extra-public`, `library/missing-public`, `release/semver`, `library/consumer-build`, `library/undeclared`, `library/extra`, `library/override`.
3. **Schemas, in one batch**: the brief (`delivery`, additive at 0.1), the config (`delivery: app | library`, additive), the pack (`deliver.library`). The prompts `interviewer.md` and `brief-writer.md`, and the case `notes-interview-vague`, change in the same merge.
4. **Engine**: `deliveryOf` reading the brief and the config; `api.json` and the surface; `release/semver`; the consumer layer; the G5 library variant.
5. **Packs 0.4.0**:
   - both, `deliver.library`: the surface lowering (Swift `package` access; Kotlin opt-in), `skills/library.md`, the registry forms (`spm`, `xcframework`, `maven`), `INTEGRATION.md`, the iOS xcconfig fragment, the consumer app templates, and the registry checks.
6. **Gates**: the G1 delivery rules, G3's `library/surface`, G4 layer 5 `consumer`, the G5 library variant.
7. One G0 re-acceptance; decisions 0150–0159; README and `docs/packs.md`.

## 9. Cost and measurements

- No dollar cap (0140); cost is reported.
- **Building calls no model.** Estimate: 8–9 days of agent work.

  | Library delivery | Days |
  |---|---|
  | Brief, interviewer and brief-writer prompts, G1 rules, G0 case label | 1.5 |
  | `deliver` contract, the surface and `api.json`, semver | 2 |
  | Library units and registry forms, both packs | 2.5 |
  | Consumer check (templates, staging, `declared`) | 2 |
  | G5 library variant, fixture | 1 |

- **Machine measurements**: §8 step 1, about half a day of Xcode and Gradle.
- **Models: $2–4.** One G0 re-acceptance ($1.5–3) and the interview case's delivery label ($0.3–0.6). The fixture's G3 and G5 run on a copy with recorded answers.
- **Human hours: 2.** The G1 sentence read once, and the fixture's measurements read.

## 10. Stop rule

Stop and bring the choice to the owner when:
- the consumer app cannot be built against the packaged library alone on a target (it needs the sources, or reaches a non-surface symbol): library delivery for that target waits;
- on iOS, neither the `spm` form nor the XCFramework brings the library's privacy manifest into the consumer app's report: the iOS library form waits;
- the open door of M16 §3.9 turns out not to hold: M17 would change a frozen file, an app unit's key, or a layer name the app tests assert;
- the work passes 12 days.
