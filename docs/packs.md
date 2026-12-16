# Writing a platform pack

> **Before the rewrite.** This document describes the TypeScript engine as it was at tag `legacy-final`. It is an input to `docs/rewrite/spec/` and is rewritten at milestone M11 of `docs/rewrite/plan.md`.

A pack turns frozen IR files into the code of one target. The engine knows no target language: everything it knows about Swift is in `packs/ios`, everything it knows about Kotlin and Gradle in `packs/android`. This page says what a pack is made of, as built at M3 and extended through M17; `schemas/pack.schema.json` is the full manifest, and wins where the two differ. It replaces the proposal in `docs/m0/pack-format.md` where the two differ.

A project gets a pack with `sherpa pack install <target>`, which copies it to `.sherpa/packs/<target>/`. From then on the project owns it. No model role can write to it.

```
packs/ios/
  pack.yaml            the manifest (schemas/pack.schema.json)
  templates/           what a program writes
  templates/stubs/     the declarations of what a model writes
  architecture.yaml    what each kind of unit may import
  rules/code.yaml      forbidden patterns, checked by a program
  skills/implementer.md   the guide the implementer reads
  skills/checklist.yaml   the statements the verifier checks at G3, one per call
  skills/<kind>.md     optional: a guide for the model units of one kind (screenView.md on iOS)
  skills/wire.md, skills/hooks.md   guides given only where wire types or neutral hooks are used
  swift-format.json    the formatter's configuration
```

## The manifest

| Field | Says |
| --- | --- |
| `target`, `version` | The name used by `--target`, and the pack's version, part of every unit key. |
| `root` | Where the code goes, `generated/<target>`. |
| `header` | The first line of every source file. `{stamp}` is replaced by the IR ID and version, the unit, the first 12 digits of the unit key and the pack version. |
| `types` | The target's name for each type of the core, with `{0}` and `{1}` for the parameters of lists and maps. |
| `reserved`, `escape` | Words an IR ID must not become as it is, and how to escape one. |
| `placeholder` | How argument `n` of a text is written in a string table. |
| `units` | The files to write. See below. |
| `lowering` | Per profile rule, the template that implements it. An IR may use a profile only if the packs of all its targets list every rule it uses. |
| `adapter` | The commands `format`, `lint`, `build`, `test`, optionally `analyze`, for ports `contract`, and `testHooks` (the tests of one IR with its hook bodies installed): a program and its arguments, no shell. The app and library forms have adapters of their own, under `deliver` (below). |
| `read` | How the engine reads the target's code and the output of its tools. See below. |
| `platform` | Free values for the pack's own templates, such as SDK and tool versions: `{{platform.minSdk}}`. |
| `dependencies` | The allowlist of packages the generated manifest may name. |
| `names` | Regular expressions of the platform's API names. G2 refuses an L0 element that contains one. |
| `viewTests` | How the pack runs its view tests (0109): `host: app` runs them hosted in a test bundle of the app project (`deliver.app.adapter.viewTests`); `hostOnly` lists texts only the test host may contain, such as a private API, never in the app's sources or its release product (`project/private-api`). |
| `hooks` | Neutral hooks (0101): `dir`, the folder of the bodies of one IR (`{target}`, `{Module}`); `imports`, the modules a body may import; `stateHolder`, the patterns a body may not match. |

## Units

A unit is one file. Each entry of `units` says what it is made from (`from`), where it goes (`path`) and who writes it (`writer`).

| `from` | One unit per |
| --- | --- |
| `workspace` | project |
| `ir` | IR file of the `kind` named |
| `type`, `error`, `type.invariants`, `stateMachine`, `useCase`, `screen` | element of that kind in the IR file |
| `strings.language` | language of the string catalog |
| `composition.feature` | feature a composition composes (the unit's `kind` is `composition`) |
| `app.language` | language of an app (app and library units) |
| `app.icon` | icon role of an app (app units) |

| `writer` | The file is |
| --- | --- |
| `template` | the template, rendered by the engine |
| `data` | data of the engine, copied: `vectors` is the frozen vectors of the IR, `featureVectors` the frozen vectors of the feature a `composition.feature` unit is for, `contractCases` the calls of a port's contract, `views` the accessibility tree of a feature's view tests; for the app and library forms also `asset`, `privacy`, `release`, `api` and `integration` (below) |
| `model` | written by the implementer, starting from the stub named by `stub` |

In `path`, the IR is named as the target needs it: for `notes.note-store`, `{Module}` is `NotesNoteStore`, `{slug}` is `notes-note-store`, `{package}` is `notes.notestore`, `{packagePath}` is `notes/notestore` and `{Port}` is `NoteStore`. `{Id}` is the element's ID in Pascal case, `{language}` the language and `{qualifier}` nothing for the source language and `-<language>` for the others.

**Rule of thumb.** A template writes anything that holds no CEL expression. A model writes what holds one. The engine has no translator from CEL to a target language (decision 0019).

A unit with `test: true` is a test. No model role can write it. A test with `hosted: true` runs hosted in the app (0109): it lives in the app project's test host, not among the package's tests. A unit of the project may name in `gates` the kinds of IR whose G3 approval is bound to it (absent: every kind).

**Guides for the implementer.** Beside `skills/implementer.md`, a model unit of kind `<kind>` is given `skills/<kind>.md` when the pack has one (0109; the iOS pack has `screenView.md`), `skills/wire.md` when its IR uses the wire types, and `skills/hooks.md` for a screen with neutral hooks. Each guide is part of what those units depend on, so a change to it writes them again.

A unit with `when: usesWire` exists only when its IR, or an IR it needs, declares a `timestamp`, a `duration` or `bytes`; a unit of the project, when any IR does. That is how a pack carries a runtime for those types without adding it to a project that uses none.

More conditions (M14): `when: viewTests`, a feature of a project whose configuration says `viewTests: true` (the data `views` is the accessibility tree the engine expects at every step, 0100; the view test prints `SHERPA-VIEW {suite, scenario, step, tree}` per step); `when: hasHooks`, a feature that declares neutral hooks (0101); `when: optional`, an optional port, whose default answers each operation with the constant its IR declares (0102). The app and library forms add `hasIcon`, `hasLaunchMark`, `hasEntitlements`, `hasCapabilities`, `hasPrivacy`, `deliversApp` and `deliversLibrary`. The adapter command `testHooks` runs the tests of an IR with the bodies of its hooks installed; G3 runs it only when a body exists.

## Timestamps, durations and bytes

These three types have one form in JSON, the same in an IR, in a vector and on every target: a timestamp is RFC 3339 in UTC with at most milliseconds (`2026-01-02T03:04:05.250Z`), a duration is seconds with an `s` (`90s`, `0.25s`), bytes are base64. The reference interpreter reads and writes that form, so the vectors hold it, and the types a pack names in `types` must decode and encode exactly that. The platforms' own types do not (a Swift `Date` is a number in JSON by default; a Kotlin `ByteArray` is equal only to itself), so both packs of the engine bring a small runtime, written by a template, with types that do: `Timestamp`, `TimeSpan` and `Bytes`.

- Make the runtime a unit of the project with `when: usesWire`, and let the build files name it under the same condition (`{{#if usesWire}}` at the top of a template of an IR; in the list of modules of a project template every module has `usesWire`).
- Say in `skills/wire.md` how the implementer writes them: comparison, arithmetic, the CEL literals `timestamp("…")` and `duration("…")`, `size()` of bytes. The engine gives that page to the implementer only for an IR that uses the types, and it is part of what those units depend on, so a project that uses none is not generated again when the page changes.

## Templates

A template is the target's text with tags:

- `{{path}}` prints a value. It is looked up in the current item first, then outwards. A missing value is an error.
- `{{#each list sep=", "}}…{{/each}}` repeats for each item. Inside, `this` is the item and `@first`, `@last`, `@index` say where it is.
- `{{#if value}}…{{else}}…{{/if}}` and `{{#unless value}}…{{/unless}}`.
- The subject of `#each`, `#if` and `#unless` is looked up in the current item only. An item that lacks an optional field must not pick up a field of the same name from the screen or file around it. `@root.` names the outermost scope.
- A block tag alone on its line leaves no empty line.

The data a template sees is the IR element with a few additions: `Id` (Pascal case), `camel`, `name` (the ID, escaped if reserved), `typeNative`, `outputNative`, `is<Kind>`; on a file, `ir` and each entry of `requires` and `ports` with the names above; in a workspace unit, `modules` (one per IR, with `kind`, `isFeature` and `requires`) and `platform`; on a screen, `fields`, `derived`, `states`, `events`, `nodes` and `routes`. `src/core/generate/view.ts` is the full list.

## Stubs

A stub is a template that renders the declarations of a model unit with no behavior. It must compile. Mark every body that is not written yet with the text `sherpa: not generated`; the engine refuses a file that still has it.

The stub is a contract in two directions:

- Templates and tests are written against its declarations.
- A program checks that the model's file declares exactly the public names of the stub.

## Tests

Tests are templates. They replay the frozen vectors: after each step of each scenario they compare the state, the fields, the derived values, the visible nodes, the calls made to ports and the navigation stack with what the reference interpreter recorded. Write one test function per scenario, named `test_<scenarioId>`: G3 looks for that name in the test run.

For a port, write a contract unit that runs the calls of `contractCases` on an implementation and prints one line per call, `SHERPA-CONTRACT ` followed by JSON: `{case, call, operation, args, result}` or `{…, error}`. The module people own calls it from a test of its own. The engine reads the lines and checks the postconditions of the IR.

**Observations, for parity.** After each step, a scenario test also prints what the state holder shows, as one line: `SHERPA-OBSERVED ` followed by JSON `{suite, scenario, step, observed}`. `suite` is the IR's ID, or `e2e:<alias>` when the test goes through a composition root. G4 compares these lines between the targets, step by step, so every pack must print the same things under the same names: `observed` holds `stack`, `screen`, `state`, `viewState`, `derived`, `visible` and `calls`, as the vectors name them. A value one pack prints and another does not is a difference.

## Compositions

Units of kind `composition` turn a composition IR into the code that holds an app together. Both packs of the engine write them with templates alone:

- a **root** (`from: ir`): a type that takes the wired ports as arguments and makes the flow of each feature. In the template, `features` lists the features with their `alias`, their module and their `ports` (`{as, wired}`); `wiredPorts` lists the ports once each; `start` is the entry feature.
- **end-to-end tests** (`from: composition.feature`, `test: true`): the scenario tests of the feature, with `viaRoot` true, so the same template can make the flow through the root instead of directly.
- the **vectors** of each feature (`writer: data, data: featureVectors`), beside those tests.

The module of a composition depends on the module of every IR it requires, directly or not. While one of those has no frozen copy at the version the composition asks for, the composition waits and nothing is written for it. A composition the pack writes with programs alone is not probed at G2 for that target: no implementer reads it.

## The app (M16)

A pack that has `deliver.app` makes an app of every composition whose `app.targets` names it (0145). `deliver` holds what the app forms share:

- `capabilities.<capability>` and `data.<kind>`: what each neutral capability and data kind of a port becomes on the target. `declares` by kind (`usage` keys, `permission`s, `background` modes), `apis` (regular expressions of the calls that need it, read at G3), `entitlement`, `category` (the privacy category). A pack needs an entry for every capability and kind an app on it uses (`app/lowering`); an entry may be `{}`.
- `reasons.<api>`: required-reason APIs, with `type`, `apis` and the `codes` a mark may give (`privacy/reason`).
- `marks`: the JSON Schema of `annotations.marks.<target>` (`ladder/mark`); `icons`: the roles and their least sizes; `ignore`: globs that are never drift (`**/xcuserdata/**`); `floors`: dated store rules, checked at G5.
- `app.units`: template and data units of kind composition (`from: ir`, `app.language`, `app.icon`; `data: asset` for a PNG, `privacy`, `release`), `app.adapter` (`buildApp`, `release`, `declared`, `package`, `launch`, and `viewTests` and `viewTestsHooks` for hosted view tests, 0109), `app.implicit` (what the build tools add on their own, `*` matches), `app.ids` (stable identifiers for a format such as Xcode's), `app.hostIds` (the stable identifiers of one feature's test host, 0109), `app.check` (the name of G4's fifth layer).

Templates of app units see `app` (the facts: `name`, `Product`, `Module`, `languages`, `ports` and `owned` with `factory` and `fromRoot`, `capabilities`, `data`, `usage`, `permissions`, `background`, `privacyData`, `reasons`, `icon`, `launchColor`, `ids`), `settings` (the project's values), `is.<field>.<value>` for a project enum, and, in a `release` unit only, `release` (`version`, `build`, `appId.debug|release`, `debugSuffix`, `placeholder`, `is`) and `identity`, from the release record (0142). A port's `{Port}Environment` and the module's `make{Port}(environment)` (`read.factory`, 0144) let the generated entry make every module.

## The library (M17)

A pack that has `deliver.library` can deliver a composition as a library for an app someone already has, when the brief's `delivery` section or the config's `delivery.<target>` says so (0150). It shares `deliver`'s tables with the app, and holds:

- `surface.<kind>`: the names the library declares in public, by kind of surface element (`library`, `composition`, `port`, `type`, `error`, `stateMachine`, `module`), with `{App}`, `{Module}`, `{Port}` and `{Type}` filled; an entry `{name, when: optional}` applies to an optional port only, `when: invariants` to a type with invariants. G3 compares them with the top-level public declarations `read.public` finds in what the library exposes (`library/extra-public`, `library/missing-public`, 0152).
- `units`: the library's units and its consumer app's, of kind composition (`data: api` for `api.json`, `integration` for `INTEGRATION.md`, `privacy`, `release`). Path placeholders add `{Library}`, the library's name.
- `adapter` (`buildLibrary`, `stage`, `buildConsumer`, `declared`, `override`, optionally `package` and `online`), `checks` (G5's local layer), `floors` (the registry's dated rules), `forms` (each registry form with its `description` and `artifacts`), `settings` (merged with the pack's, `form: library`), `implicit`, `dependencies` (what the consumer app's units may name beyond the allowlist: the library itself), `ignore` and `check` (the name of G4's fifth layer).

Templates of library units see what app units see, and `library` (the surface's `elements` and `declarations`, `name`, `form`, `modules` with `exposed`, `deps`, `hasResources`, `exposedModules`, `ports` with `operations`, `owned`, `override` and `overrides` (the port the consumer app replaces), `usage`, `purposes` (every capability's key and purpose in every language), `binaries`), `librarySettings`, `identity` (with `group` and `artifact` split from `coordinates`), and `is.libraryForm.<form>`.

## Settings and tools

`settings.<field>` declares every value a command or template needs, with its `scope` (`identity`, `project`, `machine`, `person`, `secret`), `type`, `group` and optionally `pattern`, `values`, `perEnvironment`, `unique`, `default`, `from` and `provide: tool` (0141). `sherpa target show` says where each comes from. `environments` names the pack's configuration for `debug` and `release`. `tools.<name>: {version, url, sha256, program}` pins a program the engine downloads into the user's cache and checks (`sherpa tools ensure`). `release.checks` are G5's checks of this machine: each prints `SHERPA-CHECK` lines, and `equals` names an identity field the printed `value` must equal.

## The adapter

Commands may use `{root}` (the generated code), `{work}` (a build folder outside git), `{pack}`, `{node}` (the program that runs the engine, for a pack's scripts), `{files}` (the files to format or lint, one argument each) or `{fileList}` (the same in one argument, separated by commas), the names of the IR under test (`{module}`, `{slug}`, `{package}`, `{Product}`), `{native}` (the module people own, for `contract`), and any setting of the pack (`{destination}`, `{gradle}`, `{sdk}`). A value that starts with `~/` is under the home folder. A secret never goes in `run`: a command's `env` names it as `{secret:<field>}` (`pack/secret-in-argv`). The config's `adapters.<target>` still resolves for one engine version, deprecated; a machine value there is refused.

## Reading the target

The `read` block is how the engine reads the code and the tools of a target it knows nothing about (decision 0024). Each entry is a regular expression; the engine looks for the named groups.

| Entry | Matches | Groups |
| --- | --- | --- |
| `sources` | the path of a source file: it is linted and must carry the header | |
| `problems` | a line of tool output that reports a problem; a list, the first that matches wins | `message`, `file`, `line` |
| `test`, `passed` | the line that reports one test, and the value of `result` for a test that passed | `name`, `result` |
| `public` | a declaration other files can use | `kind`, `name` |
| `import` | an import | `module` |
| `moduleImport` | not a pattern: how the code of another IR is imported, such as `{Module}` or `generated.{package}` | |
| `dependency`, `dependencyFiles` | a dependency, in the files whose path matches | `name` |

An import is allowed when it is one of the modules of `architecture.yaml` or below one: allowing `kotlinx.coroutines` allows `kotlinx.coroutines.flow`.

Make the tools print what the patterns expect. The Android pack turns on Gradle's test logging so that every test prints `Suite > test_name PASSED`, and compiles in explicit API mode so that every visible declaration says `public`.

## Rules and skills

- `rules/code.yaml`: each rule has an ID, a statement and a regular expression that must not match. Limit a rule to kinds of units with `units`. The implementer is given the statements; a program checks the patterns before any build.
- `architecture.yaml`: per kind of unit, the modules it may import besides those of the IRs its own IR requires.
- `skills/implementer.md`: how to write the target language for this pack. It goes into the implementer's prompt, so every sentence costs tokens on every call. Give patterns for what the stubs and the IR's semantics require, not a style guide.
- `skills/checklist.yaml`: statements that are true of good code, each checked by the verifier against one file per call. Write statements a quote from the file can disprove.
