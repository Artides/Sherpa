# 09 Generation (`GEN`)

## Purpose

Generation turns the frozen IR, the packs and the stored oracles into one complete native project per target under `generated/<target>/`. Programs write everything that holds no expression; a model, the implementer, writes the units that do, starting from stubs, and a loop of program checks and bounded repairs decides whether what it wrote stands. This file defines units and their keys, the generation lock, the states a generated file can be in (drift among them), the implementer loop, code people keep in place of a unit, cold generation and the cold proof, and replay: the proof that what is committed is what the engine would write again, with no model call.

## Concepts

- **Project, person, engine, model, tool, act, IR file, flow, pack, step, green light:** as in [README.md](README.md) §Words and [00-principles.md](00-principles.md). **Committed record, machine file, value hash, canonical JSON, apply, staging copy, writer lock:** as in [01-records.md](01-records.md). **Draft, frozen, frozen copy, content hash, interface, requirement, resolution, project snapshot, hook, port implementation:** as in [02-ir.md](02-ir.md). **Stored oracle, vectors, walks, oracle version, view tree:** as in [04-semantics.md](04-semantics.md).
- **Target:** a platform the project generates for, named by the project's configuration ([13-targets-release.md](13-targets-release.md)) and served by exactly one installed pack.
- **Generated tree:** `generated/<target>/`, the complete native project of one target as the engine writes it.
- **Unit declaration:** an entry of a pack that says which files to produce, from which part of the IR, at which path pattern, by which writer, of which kind, and whether the file is a test ([10-packs.md](10-packs.md)). The pack format is specified there; this file uses only the concepts.
- **Unit:** one file to produce: a unit declaration instantiated on one IR file (and, when the declaration iterates, on one element of it), or once per tree (a **workspace unit**). A unit has an **ID** (`<ir>/<declaration>/<element>`, `<ir>/<declaration>`, or `workspace/<declaration>`), a **path** in the generated tree, a **writer** and a **kind**.
- **Writer:** `template` (a pack template renders the file from data the engine projects from the IR), `data` (the engine writes the file from data it computes: test data, string catalogues, assets, privacy and release data), or `model` (the implementer writes the body from the unit's stub).
- **Model unit:** a unit whose writer is `model`. **Program unit:** a template or data unit.
- **Stub:** the file a pack's stub template renders for a model unit: the public declarations other files and the tests are written against, with no behaviour, and a stub marker that the pack names. A stub always builds against the program units beside it.
- **Slice:** the part of an IR file a model unit implements, as written in the file, together with the interfaces of the elements it references (FS-GEN-11).
- **Unit key:** the value hash of everything a unit's bytes depend on (FS-GEN-09). For a model unit it has two **halves**: **inputs** (what the file is about) and **process** (how it is written) (FS-GEN-10).
- **Header line:** the first line of a text unit that carries the pack's header mark: where the file came from (IR and version, unit, short key, pack and version). **Body:** the file without its header line.
- **Plan:** the list of every unit of a target with its key and state, computed with no write, no model and no tool (FS-GEN-12).
- **Lock:** `.sherpa/locks/<target>.json` (outside the generated tree, FS-PRIN-20), the committed record of every file of the tree: which unit, which key it was written and last validated under, and the hash of its body (FS-GEN-13).
- **State of a unit:** how the file on disk stands against the plan and the lock (FS-GEN-16). **Drift:** a state in which the tree changed while no input did (`edited`, `missing`, `unknown`).
- **Implementer:** the model role that writes and repairs model units; the **escalation implementer** is the stronger role used when the implementer's repairs are spent ([11-models.md](11-models.md)).
- **Check of an IR:** the program stages run on the files of one IR on one target: format, rules, lint, build, test (FS-GEN-28).
- **Attempt:** one check of an IR that a repair asked for, or that the engine ran after a repair session ended without asking.
- **Spec gap:** the implementer's report that the slice does not say enough to write the unit. **Test defect:** its report that a generated test is wrong.
- **Unit cache:** `.sherpa/cache/units/`, machine files holding the body a model wrote for a key, once the checks of its IR passed (FS-GEN-23).
- **Previous file:** the body a stale model unit had in the project before this generation; the implementer starts from it (FS-GEN-34).
- **Person unit:** a file of the generated tree whose bytes a person wrote and a committed record keeps, at rung **seed** or **unit** (FS-GEN-36). How a person adopts one and decides on it is in [08-flows.md](08-flows.md).
- **Code hash:** the value hash of the bodies of the units of one IR on one target, used to bind G3's verdicts ([07-gates.md](07-gates.md)) (FS-GEN-15).
- **Cold generation, cold proof:** generation with no cache and no previous file, in a copy that is thrown away (FS-GEN-39 to FS-GEN-41).
- **Replay:** the read that computes what generation would do on every target and passes only when it would do nothing (FS-GEN-42).
- **Tool recording:** recorded answers of the platform tools, used by tests instead of the real tools ([00-principles.md](00-principles.md) FS-PRIN-19).

## Rules

### What is generated

#### FS-GEN-01 A generated tree holds only what the engine wrote

`generated/<target>/` holds exactly: the file of every unit of the target's plan, the lock, and names the target's pack declares as its tools' own (for example a tool's per-user state), which the engine never reads, hashes or reports. The engine itself ignores no other name: it names no platform folder (FS-PRIN-17). Build products are written under `.sherpa/cache/build/<target>/`, never in the generated tree. Nothing under `generated/<target>/` is edited by hand ([00-principles.md](00-principles.md) FS-PRIN-04); code people own lives under `native/<target>/`, which the engine never writes and never lists in a lock.

- **Source:** old docs `docs/sherpa.md` §1.1, §2.6; decisions 0030 (build output not looked at), 0145 (`deliver.ignore`); observed behaviour (ts-oracle-2 `src/core/generate/drift.ts`: the names `build` and `DerivedData` and every dot-folder were skipped by the engine itself).
- **Acceptance:**
  - `fs_gen_01_tree_is_plan_plus_lock`: *Given* Lend generated for iOS, *when* the files under `generated/ios/` are listed without the pack's ignored names, *then* they are exactly the paths of the plan's units.
  - `fs_gen_01_engine_ignores_no_folder_by_itself`: *Given* a pack that declares no ignored name and a file `generated/ios/build/x.txt` the engine did not write, *when* drift runs, *then* the file is reported `unknown`.
  - `fs_gen_01_pack_ignored_name_is_not_read`: *Given* the iOS pack declaring a tool's per-user folder as ignored and a file inside it, *when* drift, plan and replay run, *then* none reports or hashes it.

#### FS-GEN-02 Code comes from frozen versions only

A target is generated from the frozen state of the project: for every IR ID, its highest frozen version, read from its frozen copy ([02-ir.md](02-ir.md) FS-IR-71), with each requirement resolved among frozen versions only. A draft is never generated, and an open draft of a file changes nothing in the plan: the files generated from its last frozen version stay `current`. A frozen file whose requirement has no frozen version in range, or whose range excludes the highest frozen version of its provider, is **waiting**: none of its units, and none of the units of a file that requires it, enter the plan, and the plan names it with `gen/waiting` and the requirement at fault. Each IR ID is generated at one version per target.

- **Source:** decision 0020; observed behaviour (ts-oracle-2 `src/core/generate/plan.ts`: "code comes from frozen IR files only"; a composition built on a version other than the frozen one waits, with the reason); new: the plan reads frozen copies, so a draft does not suspend generation of the version before it.
- **Acceptance:**
  - `fs_gen_02_draft_is_not_generated`: *Given* Lend generated, then `lend.loans` bumped to a draft 0.2.0 with a changed guard, *when* the plan is computed, *then* the units of `lend.loans` are those of 0.1.0 and every one is `current`.
  - `fs_gen_02_out_of_range_provider_waits`: *Given* frozen `lend.app` 0.1.0 requiring `lend.loans` `^0.1.0` and `lend.loans` 0.2.0 frozen, *when* the plan is computed, *then* `lend.app` is reported `gen/waiting` naming that requirement and none of its units is planned.

#### FS-GEN-03 The targets and what each generates

The targets are those the project's configuration names ([13-targets-release.md](13-targets-release.md)); a target without an installed pack is refused (`gen/no-pack`, exit 5). Every generated IR file that is not a composition is generated on every target. A composition is generated only on the targets its `app.targets` names; a target it names that is not a project target reports `ir/app/target` ([02-ir.md](02-ir.md)). Which delivery form a composition takes on a target (app or library) is decided in [13-targets-release.md](13-targets-release.md); generation writes the units the pack declares for that form.

- **Source:** decisions 0028, 0145, 0150; observed behaviour (ts-oracle-2 `src/core/generate/drift.ts` `targetsOf`: the targets of frozen compositions, else every pack); new: the configuration names the targets.
- **Acceptance:**
  - `fs_gen_03_target_without_pack_is_refused`: *Given* a configuration naming a target `web` with no pack installed, *when* `generate` runs on it, *then* it is refused with `gen/no-pack`, exit 5, and nothing is written.
  - `fs_gen_03_composition_only_on_its_targets`: *Given* a copy of Lend whose `lend.app` names only `ios`, *when* the Android plan is computed, *then* it holds the units of the seven other files and no unit of `lend.app`.

### Units

#### FS-GEN-04 A unit is a unit declaration instantiated on the IR

For a target, the engine instantiates each unit declaration of its pack: once per tree for a workspace declaration; once per IR file of the declared kind; or once per element of the declared collection of each such file. A declaration's conditions (a project setting, the use of a feature of the IR, a delivery form) are evaluated on the project; a declaration whose condition is false yields no unit. The unit's path is the declaration's pattern filled from the IR (module and element names through the pack's naming rules). Two units of one target with the same path are refused (`gen/path-collision`, naming both units, exit 5); a path that is absolute, holds `..`, leaves the generated tree, or names the lock is refused (`gen/path-outside`, exit 5). Unit IDs are unique in a target.

- **Source:** old docs `docs/sherpa.md` §7.1 (`from`, `writer`, `kind`, `test`, `when`, `hosted`); observed behaviour (ts-oracle-2 `src/core/generate/plan.ts`: unit IDs `<ir>/<declaration>/<element>` and `workspace/<declaration>`); new: collisions and paths outside the tree are refused.
- **Acceptance:**
  - `fs_gen_04_one_unit_per_element`: *Given* the iOS pack declaring a model unit per screen and `lend.loans` with three screens, *when* the plan is computed, *then* it holds `lend.loans/screenModel/LoanList`, `…/LoanDetail` and `…/AddLoan`, each at its own path.
  - `fs_gen_04_path_collision_is_refused`: *Given* a pack whose two declarations fill to the same path for `lend.loans`, *when* the plan is computed, *then* it is refused with `gen/path-collision` naming both units.
  - `fs_gen_04_path_outside_is_refused`: *Given* a declaration whose pattern fills to `../native/ios/x.swift`, *when* the plan is computed, *then* it is refused with `gen/path-outside`.

#### FS-GEN-05 Programs write what holds no expression; a model writes the rest; no model writes a test

Program units hold everything that has no IR expression in it: types, errors, port protocols and fakes, screen contracts, navigation, strings, motion tokens, project and build files, and every test. A model unit is declared only for an element whose behaviour is an expression (invariants, lifecycles, use cases, screen state holders and views). A unit marked as a test, and any unit of a delivery form, is a program unit; a pack declaring either with the writer `model` is refused when it loads ([10-packs.md](10-packs.md) FS-PACK-14, `pack/unit`), so no plan ever holds one. Tests are data-driven: they replay the stored vectors and walks step by step and compare what the code observes with what the interpreter recorded.

- **Source:** decision 0019; decision 0145 (delivery units are never a model's); old docs `docs/sherpa.md` §7.1.
- **Acceptance:**
  - `fs_gen_05_model_test_declaration_is_refused`: *Given* a pack declaring a test unit with writer `model`, *when* `generate` runs, *then* it stops before any plan with the pack's `pack/unit` and exits 5.
  - `fs_gen_05_tests_are_program_units`: *Given* Lend's iOS and Android plans, *when* their units are listed, *then* every unit marked as a test has writer `template` or `data`.

#### FS-GEN-06 Program units are pure functions of committed inputs

The bytes of a program unit depend only on: its template and the pack's version, the engine's typed projection of the frozen IR that the template sees ([10-packs.md](10-packs.md)), the stored oracles, the project-scope settings of the target, and assets the IR binds by hash. They never depend on a machine or person value (a path, a device, an SDK location, a key), the clock, the environment, a random source, the order of a directory listing or of a hash map. Two machines render the same bytes for every program unit of the same project.

- **Source:** old docs `docs/sherpa.md` §1.2 (D1); principle FS-PRIN-05, FS-PRIN-16; decision 0141 (settings scopes).
- **Acceptance:**
  - `fs_gen_06_machine_values_do_not_reach_templates`: *Given* two copies of Lend with different simulator, SDK and destination settings in their settings folders, *when* every program unit is rendered on each, *then* the bytes are equal.
  - `fs_gen_06_rendering_is_deterministic`: *Given* Lend, *when* the program units of a target are rendered twice in one process and once in another with a different directory order, *then* the three results are byte-identical.

#### FS-GEN-07 The header line names the origin; the body is what is hashed

Every text unit whose format has comments starts with a header line: the pack's header mark followed by the stamp (the IR ID and version, the unit's declaration and element, the first 12 hex digits of its key, the pack and its version). A unit in a format without comments has no header line. The **body** is the file without the first line that holds the header mark; for a file without one, the body is the whole file. The lock's content hash, drift, restore, reuse, the unit cache and the code hash all use the body. A change of the header line alone is not drift; a change of the body is.

- **Source:** decisions 0020, 0045 ("The body"); old docs `docs/sherpa.md` §2.6.
- **Acceptance:**
  - `fs_gen_07_header_edit_is_not_drift`: *Given* a generated Swift unit of Lend, *when* only its header line is changed on disk and drift runs, *then* the unit is not reported as drift.
  - `fs_gen_07_body_edit_is_drift`: *Given* the same unit, *when* one character of its body changes, *then* drift reports it `edited`.

#### FS-GEN-08 Test data are the stored oracles without their provenance

The data units that carry test data (vectors, walks, expected view trees) are written from the stored oracles of the frozen version ([04-semantics.md](04-semantics.md) FS-SEM-38) and never recomputed by generation. They carry the records only: the IR version and content hash the stored oracle names are left out, so a new version with equal records gives equal bytes. When a stored oracle is rewritten (FS-SEM-41), the data units written from it change their key and are written again at the next generation, which changes the code hash of the IR (FS-GEN-15).

- **Source:** decisions 0019, 0050; decision 0045 (`version` and `irHash` left out of the hash); new: they are left out of the file rather than out of the hash.
- **Acceptance:**
  - `fs_gen_08_patch_version_keeps_test_data`: *Given* `lend.domain` 0.1.0 generated and a 0.1.1 frozen with only a description changed, *when* the plan is computed, *then* the domain's test-data units have the same key and bytes.
  - `fs_gen_08_rewritten_oracle_regenerates_test_data`: *Given* `vectors.write` changed the stored vectors of `lend.loans`, *when* the plan is computed, *then* its test-data units are `stale` and no other unit of `lend.loans` is.

### Keys

#### FS-GEN-09 A unit's key is the hash of everything its bytes depend on

A unit's key is a value hash ([01-records.md](01-records.md) FS-REC-13) under purpose `unit-key/1`:

- a **template unit:** the template text, the projection it sees without the header line's text, the pack's ID and version, and the path;
- a **data unit:** its kind and the hash of the bytes the engine computes for it;
- a **model unit:** its two halves (FS-GEN-10).

The key never holds the IR's version, a time, a machine or person value, the provider, the effort, the timeout, or anything that changes no byte of the unit. The same key means the same body; a different body needs a different key.

- **Source:** decisions 0020, 0045; old docs `docs/sherpa.md` §7.2; plan §3.8.
- **Acceptance:**
  - `fs_gen_09_version_is_not_in_the_key`: *Given* Lend generated, *when* `lend.domain` is frozen again at 0.1.1 with the same content but its version, *then* every unit of `lend.domain` keeps its key.
  - `fs_gen_09_template_change_moves_the_key`: *Given* the iOS pack with one byte of the screen-contract template changed, *when* the plan is computed, *then* exactly the units of that declaration change their keys.

#### FS-GEN-10 The two halves of a model unit's key

A model unit's key is the value hash under `unit-key/1` of its two halves, each a value hash of its own:

- **inputs** (purpose `unit-inputs/1`): the slice (FS-GEN-11), the rendered stub, the path, and the pack's guides that depend on what the slice uses (for example the guide of the wire types or of hooks, when the slice uses them);
- **process** (purpose `unit-process/1`): the implementer's resolved model ID and the versions of its prompt files ([11-models.md](11-models.md) FS-MODEL-16), the pack's guide for the unit's kind, the pack's code rules, the team's code-side rules, and the pack's version.

The effort, the provider and the timeout of the role are provenance only (FS-GEN-13). When only the process half changes, the unit is `revalidate`, not `stale` (FS-GEN-25).

- **Source:** decision 0045 ("The two halves of the key"); decision 0054 (the timeout is not in the prompt hash); decision 0070 (provenance).
- **Acceptance:**
  - `fs_gen_10_new_model_moves_process_only`: *Given* Lend generated, *when* the implementer's model ID changes in the configuration, *then* every model unit's process half changes, no inputs half changes, and every model unit is `revalidate`.
  - `fs_gen_10_effort_moves_nothing`: *Given* the same project, *when* the implementer's effort and timeout change, *then* no key changes.

#### FS-GEN-11 The slice is the element and the interfaces it reads

The slice of a model unit is the element it implements as the frozen file writes it (prose included), together with what the element reads from elsewhere: the interfaces ([02-ir.md](02-ir.md)) of the types, errors, operations, use cases, routes and strings it references, in its own file and in the files it requires, and the hooks attached to it. A change to an element the unit neither implements nor references, in any file, leaves the slice and the key unchanged. The slice is serialized as canonical JSON for hashing and in one fixed text form for the implementer.

- **Source:** decision 0020 ("its slice of the IR as written in the file, the interface snapshots it sees"); S6-02 (slice-level cache keys, plan §6.2); observed behaviour (ts-oracle-2 `src/core/generate/plan.ts`: a screen's slice holds the screen, its routes, the signatures of the use cases, the errors, and its hooks only when it has some).
- **Acceptance:**
  - `fs_gen_11_unrelated_change_keeps_key`: *Given* Lend generated, *when* a new version of `lend.loans` changes only the AddLoan screen, *then* the key of `lend.loans/screenModel/LoanList` is unchanged.
  - `fs_gen_11_referenced_interface_moves_key`: *Given* the same project, *when* a new version of `lend.domain` adds a field to `Loan`, *then* the key of every model unit whose slice references `Loan` changes and no other.

### The plan

#### FS-GEN-12 The plan is a read

`generate.plan {target}` returns, for every unit of the target in path order: its ID, path, writer, kind, IR and version, element, whether it is a test, its key and for a model unit its halves, and its state (FS-GEN-16); then the files the lock records that no unit plans (which `generate` would remove) and the waiting files with their reasons (FS-GEN-02). It writes nothing, calls no model, runs no tool, and answers while a write runs.

- **Source:** old docs `docs/sherpa.md` §7.2 (`generate --plan`); principle FS-PRIN-13.
- **Acceptance:**
  - `fs_gen_12_plan_writes_nothing`: *Given* Lend with one stale unit, *when* `generate.plan` runs, *then* the project and the settings folder are byte-identical before and after, and no model or tool was started.
  - `fs_gen_12_plan_names_removals`: *Given* a lock entry for a unit of a screen that the frozen IR no longer has, *when* the plan is computed, *then* that path is listed for removal.

### The lock

#### FS-GEN-13 What the lock holds

The lock of a target is a committed JSON record ([01-records.md](01-records.md) FS-REC-08) with: `format` (`1`), `target`, `pack` (its ID and version), and `files`, a map from each path of the tree (relative to it) to an entry:

- `unit`, `writer`, and for a unit of an IR `ir` and `version`;
- `key`: the key the bytes were written under; `validatedUnder`: the key the checks last passed under;
- for a model unit, `inputs` and `process`: the halves of `validatedUnder`;
- `content`: the hash of the body;
- `origin`: `engine` or `person`, and for a person unit its `rung`;
- for a unit a model wrote, `provenance`: the model, the provider, the effort, the hash of the call that wrote the body ([11-models.md](11-models.md)), and `repairs`, the number of repair attempts that body took. Provenance enters no key and no hash.

The lock lists no file of `native/`, no ignored name and not itself.

- **Source:** decisions 0020, 0045, 0070; old docs `docs/sherpa.md` §2.7; new: `format` restarts at 1 with new hashes, `origin` is always present, `repairs` is recorded (for FS-GEN-40).
- **Acceptance:**
  - `fs_gen_13_model_entry_fields`: *Given* Lend generated, *when* the lock entry of `lend.loans/useCase/lendThing` is read, *then* it has every field above, `origin: engine`, and its `content` equals the hash of the file's body.
  - `fs_gen_13_lock_is_canonical`: *Given* the same lock, *when* it is parsed and written again, *then* the bytes are unchanged.

#### FS-GEN-14 The lock changes only with the files it describes

The lock is written only by a write that also writes the tree it describes, in the same apply ([01-records.md](01-records.md) FS-REC-17): `generate`, `drift --restore`, and the acts on person units ([08-flows.md](08-flows.md)). A file enters the lock, or changes its entry, only after the checks of its IR passed on it, or when it is a program unit. A lock whose `format` is not one the engine writes, or that is not valid against its schema, is refused (`gen/lock-format`, exit 5) by every write on that target, and reported by drift and replay; there is no migration.

- **Source:** decisions 0020 ("a file enters the lock … only after the checks of its IR pass"), 0045 (format and migration), 0206 (no compatibility); principle FS-PRIN-14.
- **Acceptance:**
  - `fs_gen_14_old_lock_is_refused`: *Given* a lock with `format: 2` from the old engine, *when* `generate` runs on its target, *then* it is refused with `gen/lock-format`, exit 5, and nothing changes.
  - `fs_gen_14_failed_check_leaves_lock`: *Given* a generation whose check of `lend.loans` fails beyond repair, *when* it ends, *then* the project's lock and tree are byte-identical to before.

#### FS-GEN-15 The code hash of an IR on a target

The code hash of an IR on a target is the value hash under `code/1` of the list, in path order, of `{path, content}` for every unit of that IR on that target, test and data units included, plus, for a port, the hash of every file of its implementation module under `native/<target>/` (path and bytes) and, for a feature, of its hook bodies there. Headers do not enter it (FS-GEN-07), so a new version that changes no body keeps it. G3's verdicts are bound to it ([07-gates.md](07-gates.md)).

- **Source:** decisions 0022 (the approval bound to the lock entries and the native module), 0045 (G3's code hash uses the body); new: one defined hash, with hook bodies.
- **Acceptance:**
  - `fs_gen_15_native_change_moves_port_hash`: *Given* Lend generated, *when* one byte of the iOS loan-store module under `native/ios/` changes, *then* the code hash of `lend.loan-store` on iOS changes and that of every other IR does not.
  - `fs_gen_15_restamp_keeps_hash`: *Given* `lend.domain` frozen again at 0.1.1 with equal content, *when* it is generated, *then* its code hash on both targets is unchanged.

### States and drift

#### FS-GEN-16 The state of a unit

Each unit of the plan, and each file of the tree, is in exactly one state, decided in this order:

| State | Condition | Blocks a commit | Fails G3 and G4 |
|---|---|---|---|
| `missing` | the lock has an entry, the file is gone | yes | yes |
| `new` | no entry and no file: never generated | no | yes |
| `in-change` | the body differs from the lock and a person declared the edit ([08-flows.md](08-flows.md)) | no | yes |
| `edited` | the body differs from the lock's `content`, with no declaration; or a person unit whose record does not hold | yes | yes |
| `stub` | a model unit whose body still holds the stub marker | no | yes |
| `person` | a person unit whose record holds and `validatedUnder` is the plan's key | no | no |
| `needs-revalidation` | a person unit whose record holds and whose key changed | no | yes |
| `current` | `validatedUnder` is the plan's key | no | no |
| `revalidate` | a model unit whose `inputs` equal the plan's and whose `process` differs | no | yes |
| `stale` | any other change of key | no | yes |
| `unknown` | a file of the tree that no unit plans and the lock does not record | yes | yes |

A file the lock records that no unit plans is listed for removal (FS-GEN-26) and is `edited` if its body differs from its entry. `current` with a header line other than the plan's is still `current`; generation only restamps it (FS-GEN-22).

- **Source:** decisions 0020, 0030, 0045, 0090; old docs `docs/sherpa.md` §7.3; observed behaviour (ts-oracle-2 `src/core/generate/write.ts` `stateOf`: the order of the tests); new: `new` separates a file never generated from a stale one.
- **Acceptance:**
  - `fs_gen_16_each_state_is_reached`: *Given* a copy of Lend arranged so that one unit is in each state of the table, *when* the plan is computed, *then* each unit reports its state and no other.
  - `fs_gen_16_edited_wins_over_stale`: *Given* a model unit whose key changed and whose body was also edited, *when* the plan is computed, *then* it is `edited`.

#### FS-GEN-17 Drift is a read with an exit

`drift {target?}` computes the state of every unit and file of one target, or of every target, and reports each one not `current` or `person` as a diagnostic `gen/drift` with the path, the unit, the state, and whether `drift --restore` can restore it. It exits 1 when any file is `edited`, `missing` or `unknown`, and 0 otherwise (the other states are reported and settled by generation, not by a person). It calls no model, runs no tool and writes nothing. A target whose lock is refused (FS-GEN-14) reports `gen/lock-format` and exits 1.

- **Source:** decision 0030; old docs `docs/sherpa.md` §7.3; principles FS-PRIN-04, FS-PRIN-13.
- **Acceptance:**
  - `fs_gen_17_edit_exits_1`: *Given* Lend with one generated Kotlin file edited, *when* `drift` runs, *then* it reports `gen/drift` with state `edited` for that file and exits 1.
  - `fs_gen_17_stale_exits_0`: *Given* Lend after a new frozen version of `lend.domain` and before generation, *when* `drift` runs, *then* it reports the stale units and exits 0.
  - `fs_gen_17_drift_writes_nothing`: *Given* either project, *when* `drift` runs, *then* the tree is byte-identical before and after.

#### FS-GEN-18 Restore puts back what needs no model

`drift --restore {target?, paths?}` is a write that puts back, for `edited` and `missing` files whose lock entry was validated under the plan's key, the bytes the engine knows without a model: a program unit is rendered again; a model unit is taken from the unit cache when the cached body has the lock's `content`; a person unit is taken from its canonical copy (FS-GEN-36). Restored files are written through an apply with their header lines. Every other drift (an `unknown` file, a model unit with no cache entry, a file whose entry is not validated under the plan's key) is left as it is and named. Restore never changes the lock, never calls a model and never removes a file. It exits 0 when nothing blocking is left, 1 otherwise.

> **Note 2026-12-18 (M9, Q-PROTO-8 of [14-protocol.md](14-protocol.md)):** `drift --restore` in this file names the method `drift.restore`; the command line spells it `sherpa drift restore` (one spelling per command, from the method table). The rule is otherwise unchanged.

- **Source:** decision 0030 (`--restore`); observed behaviour (ts-oracle-2 `src/core/generate/drift.ts` `restoreDrift`: unknown files are left for a person; a restore limited to given paths).
- **Acceptance:**
  - `fs_gen_18_template_file_is_restored`: *Given* an edited template unit of Lend, *when* `drift --restore` runs, *then* the file has its engine bytes again, the lock is unchanged, and `drift` exits 0.
  - `fs_gen_18_uncached_model_unit_is_left`: *Given* an edited model unit on a clean clone with an empty unit cache, *when* `drift --restore` runs, *then* the file is left as it is, named, and the exit is 1.
  - `fs_gen_18_unknown_file_is_never_removed`: *Given* an `unknown` file in the tree, *when* `drift --restore` runs, *then* the file is still there and named.

#### FS-GEN-19 The pre-commit hook

`hook install` writes a git pre-commit hook at the repository's `.git/hooks/pre-commit` that runs `drift` on the project and refuses the commit when it exits 1. The hook carries a mark the engine recognises; an existing hook without that mark is never overwritten (`hook/exists`, exit 5), and one with it is rewritten. The hook holds no machine path of the engine beyond the command name. Outside a git repository the command is refused (`hook/no-repository`, exit 5). The hook is a convenience a person can skip; G4's drift layer is the check that cannot be skipped ([07-gates.md](07-gates.md)).

- **Source:** decision 0030; old docs `docs/sherpa.md` §1.1; observed behaviour (ts-oracle-2 `src/core/api.ts` `hookInstall`: a hook sherpa did not write is left alone, recognised by a marker line).
- **Acceptance:**
  - `fs_gen_19_hook_refuses_drifted_commit`: *Given* the hook installed and a generated file edited and staged, *when* `git commit` runs, *then* the commit is refused.
  - `fs_gen_19_foreign_hook_is_kept`: *Given* a pre-commit hook written by a person, *when* `hook install` runs, *then* it is refused with `hook/exists` and the hook keeps its bytes.

### Generating

#### FS-GEN-20 Generation runs in a staging copy and applies all or nothing

`generate {target?}` computes its result in a staging copy of the project ([08-flows.md](08-flows.md)): program units, stubs, model units, checks, repairs and the lock. When every IR of every target asked for is complete (its checks passed and nothing waits for a person), the files that differ, the files to remove and the locks are applied to the project in one journaled apply ([01-records.md](01-records.md) FS-REC-17), with the generation reports. Otherwise nothing of the tree, the locks or the reports is applied, the command names what stopped (FS-GEN-30 to FS-GEN-33), and it exits 3 when a person must act, 1 when a tool failed. A flow runs generation the same way inside the staging copy of its green light, where the apply is the flow's. The unit cache and the call cache are the project's machine files, shared with the staging copy, so work paid for in a run that applied nothing is not paid again.

- **Source:** decisions 0180 (the Result in a copy, swapped in whole), 0187 (a failure after the green light changes nothing); plan §3.10; principle FS-PRIN-14. Differs from decision 0020 ("failed work stays on disk").
- **Acceptance:**
  - `fs_gen_20_failure_changes_nothing`: *Given* Lend and a recording in which the build of `lend.friends` fails beyond repair, *when* `generate` runs on iOS, *then* it exits 3 and the project is byte-identical to before (M4; the two-target case below comes with the command in M9).
  - `fs_gen_20_second_target_failure_changes_nothing`: *Given* Lend with a stale unit on each target, and a recording in which the Android build fails beyond repair, *when* `generate` runs on both, *then* the project is byte-identical to before, including the iOS tree and lock.
  - `fs_gen_20_paid_work_is_not_paid_again`: *Given* the same run, *when* the Android failure is fixed in the recording and `generate` runs again, *then* no call is made again for the iOS unit, which comes from the unit cache.

#### FS-GEN-21 Programs first; a stale model unit stands as its stub

A generation of a target first writes, in the staging copy, every program unit whose bytes differ, and puts the stub in place of every model unit that is `new`, `missing` or `stale` (its body in the project stays available as the previous file, FS-GEN-34). Only then are the IR files generated, one at a time, each after every file it requires; files with no order between them go by IR ID. A `current`, `revalidate`, `person`, `needs-revalidation`, `in-change` or `edited` file is not replaced by a stub. Because a stub builds against the program units beside it, a check of one IR never fails on the old code of another IR's stale unit.

- **Source:** decision 0035; decision 0045 (`revalidate` is not stubbed); old docs `docs/sherpa.md` §7.4.
- **Acceptance:**
  - `fs_gen_21_stale_unit_of_later_ir_is_stubbed`: *Given* a new frozen `lend.loans` that removes an event its old state holder used, *when* `generate` checks `lend.domain` first, *then* the domain's build succeeds because the state holder stands as its stub, and no attempt of the domain is spent.
  - `fs_gen_21_order_follows_requirements`: *Given* Lend's eight files, *when* their generation order is listed, *then* every file comes after each file it requires, and ties go by IR ID.

#### FS-GEN-22 Unchanged inputs: no call and no byte; a header is only restamped

When every unit of a target is `current` or `person` and no file is to be removed, `generate` calls no model, runs no tool, and changes no byte of the project, its lock or its reports. A `current` unit whose header line differs from the plan's (a new version of its IR that changed nothing the unit depends on) is restamped: its header line is rewritten, its body and content hash stay, its lock entry's `version` moves, and no check runs.

- **Source:** decisions 0020 (header restamp), 0045; old docs `docs/sherpa.md` §1.2 (D1, D3); principle FS-PRIN-05.
- **Acceptance:**
  - `fs_gen_22_rerun_is_quiet`: *Given* Lend generated, *when* `generate` runs on both targets with a provider that refuses every call and a tool recording that answers nothing, *then* it exits 0, nothing is started and `git status` is clean.
  - `fs_gen_22_restamp_writes_only_headers`: *Given* `lend.domain` frozen again at 0.1.1 with equal content, *when* `generate` runs, *then* only header lines of its units and their lock entries' `version` change, with no model call and no tool run.

#### FS-GEN-23 The unit cache

After the checks of an IR pass, the engine writes to `.sherpa/cache/units/` the body of every model unit of that IR that a model wrote in this run, or that passed revalidation, under the key it is now validated under, with its provenance. When a model unit is to be written and the cache holds a body for its key, that body is used with no model call, and it is checked with its IR like any written unit. The cache never holds a person's bytes. Deleting the cache never changes a result, only whether a call is needed.

- **Source:** decision 0020 (`.sherpa/cache/units/<key>.json`); decision 0090 ("a person's bytes are never written to the unit cache"); principle FS-REC-02.
- **Acceptance:**
  - `fs_gen_23_cache_answers_without_a_call`: *Given* `lend.loans` generated, and then its tree and lock reset to before by git, *when* `generate` runs with a provider that refuses every call, *then* every model unit of `lend.loans` comes from the cache and the bytes equal the first generation's.
  - `fs_gen_23_person_bytes_never_cached`: *Given* a person unit renewed by generation, *when* the unit cache is listed, *then* no entry holds its body.

#### FS-GEN-24 Reuse from another tree

`generate.reuse {target, from}` reads another project's generated tree of the same target with its lock, and puts into this project's unit cache the body of every entry with `origin: engine` and writer `model` whose file's body has the entry's `content`, under its `validatedUnder` key. It skips person units, files that are not what their lock says, and entries of a lock it refuses. It changes no file of the project outside the cache and calls no model; a following `generate` finds those bodies as cached units.

- **Source:** decision 0039 (`--reuse`); decision 0090 (limit: a person's entry was taken, to be skipped); old docs `docs/sherpa.md` §7.2.
- **Acceptance:**
  - `fs_gen_24_reuse_fills_the_cache`: *Given* a worktree of Lend generated and a second checkout with an empty cache whose model units are stale, *when* `generate.reuse` from the first runs and then `generate`, *then* no model is called and the trees are equal.
  - `fs_gen_24_person_units_are_skipped`: *Given* a source tree with one person unit, *when* reuse runs, *then* that body is not in the cache.

#### FS-GEN-25 Revalidation checks the bytes before anyone writes them again

A `revalidate` unit keeps its bytes: generation runs the check of its IR (FS-GEN-28) on them with no model call. When the check passes, `validatedUnder`, `inputs` and `process` move to the plan's key, `key` stays, the provenance stays, and the body enters the unit cache under the new key. When it fails, every `revalidate` unit of that IR becomes `stale` and is written again as stale units are, with its bytes as the previous file; no repair of the old bytes is attempted. Revalidation runs the program stages of the check only; G3's other layers run on the code hash as [07-gates.md](07-gates.md) says.

- **Source:** decision 0045 ("A sixth state, `revalidate`", "What is not built yet"); decision 0107 (the sample's model units only revalidate).
- **Acceptance:**
  - `fs_gen_25_new_model_costs_no_call`: *Given* Lend generated, *when* the implementer's model ID changes and `generate` runs with every check passing in the tool recording, *then* no model is called, every model file keeps its bytes, and the lock's `validatedUnder` of each is the new key.
  - `fs_gen_25_failed_revalidation_writes_again`: *Given* the same change and a tool recording in which the domain's build fails, *when* `generate` runs, *then* the domain's model units are written by the implementer with their old bytes as previous files.

#### FS-GEN-26 Units that are gone are removed

A file the lock records that the plan no longer has (an element removed in a new frozen version, a declaration removed from the pack, a target dropped by a composition) is removed from the tree and its entry from the lock, in the apply of the generation, and listed in the generation report. A person unit is never removed this way: its removal is an escalation `gone` that waits for a person (FS-GEN-37).

- **Source:** observed behaviour (ts-oracle-2 `src/core/generate/write.ts` `materialize`: files of units that are gone are removed with their entries); new: a person unit's removal needs a person.
- **Acceptance:**
  - `fs_gen_26_removed_screen_removes_its_files`: *Given* a frozen `lend.friends` 0.2.0 without the AddFriend screen, *when* `generate` runs, *then* every file of AddFriend's units is gone on both targets, the locks have no entry for them, and the report lists them.
  - `fs_gen_26_person_unit_is_not_removed`: *Given* the adopted unit of Lend and a new frozen version without its element, *when* `generate` runs, *then* nothing is applied and the command waits for a person with the escalation `gone`.

### The implementer loop

#### FS-GEN-27 First writing: one call per unit, from the slice

A model unit that needs writing, and has no cached body, gets exactly one call to the implementer, with structured output and no tools. The call holds: the unit's slice and stub, the pack's guides for its kind, the program units of its IR and of the IR files it requires, the stubs of the other model units of its IR, the previous file when there is one (FS-GEN-34), and the code rules. It never holds a test, a test-data file, a file of `native/`, a person unit's bytes, an IR file outside the slice, or a value of the meter ([00-principles.md](00-principles.md) FS-PRIN-12). The answer is the body of the file or a spec gap naming the element. The engine writes the body under the unit's header at the unit's path and nowhere else. The first-writing calls of one IR's units are independent and run in parallel as [11-models.md](11-models.md) FS-MODEL-33 says; the result equals that of sequential calls.

> **Note 2026-12-18 (M9):** the implementer's calls are labelled `gen.write:<unit>:<hash8 of the request>` (the unit's ID with characters a label cannot hold replaced by `-`) and `gen.repair:<ir>:<hash8 of the failure>:<attempt>`, each turn `#<n>`; prompt files `implementer.md` and `implementer-repair.md`, used by the implementer and the escalation implementer. A repair session's tools are `read`, `write`, `check`, `specGap` and `testDefect`; a passing check, a spec gap or a test defect ends it.

- **Source:** decision 0021 ("First writing"); decision 0090 (person units are out of reach); S6-01 (parallel calls, plan §6.2).
- **Acceptance:**
  - `fs_gen_27_call_holds_no_test`: *Given* a recorded provider that captures each prompt, *when* `lend.loans` is generated, *then* no prompt holds the text of a test unit, of a test-data unit or of a file under `native/`.
  - `fs_gen_27_parallel_equals_sequential`: *Given* the same recording, *when* `lend.loans` is generated once with parallel calls and once sequentially, *then* the trees, locks and call logs (order aside) are equal.

#### FS-GEN-28 The check of an IR: stages in order, the first failure ends it

The check of an IR on a target runs, in this order, stopping at the first stage that fails: **format** (the pack's formatter on the IR's model units, whose output becomes their bytes); **rules** (FS-GEN-29); **lint**; **build**; **test** (every generated test of the IR runs and passes, every scenario and walk of its stored oracles has a test that ran, and every step a test observed equals its stored record: the `SCENARIO-OBSERVED` line's `stack`, `screen`, `state` and `derived` are the record's, its `fields` are the record's `viewState`, its `visible` names each node of the record's `view` with its `enabled`, a node without one counting as usable and a node of a list's rows named by its first row, and its `calls` are the record's; a test asserts nothing itself, [10-packs.md](10-packs.md) FS-PACK-19) (amended in M4, 2026-12-17). Format, lint, build and test are the pack's adapter commands, run with no shell, their output read by the pack's declared rules ([10-packs.md](10-packs.md)); under tests they are answered by tool recordings. The check reports the stage that failed and its problems, each with the file and line it names when the pack's reading gives one.

- **Source:** decisions 0021, 0022 ("each scenario's test must have run and passed"); old docs `docs/sherpa.md` §7.4, §7.6; principle FS-PRIN-19.
- **Acceptance:**
  - `fs_gen_28_first_failure_ends_the_check`: *Given* a tool recording in which lint fails for `lend.domain`, *when* its check runs, *then* it reports stage `lint` and no build or test was asked of the recording.
  - `fs_gen_28_observation_that_differs_fails`: *Given* a test output whose first observation of a `lend.loans` scenario has another `state` than its record, *when* the test stage reads it, *then* it fails naming `state`.
  - `fs_gen_28_missing_scenario_test_fails`: *Given* a recording whose test output omits one scenario of `lend.loans`, *when* its check runs, *then* the stage `test` fails naming that scenario.

#### FS-GEN-29 Program rules on model-written code

The rules stage checks each model unit of the IR, with no tool, and reports each failure as `gen/rules/<rule>`: `stub-left` (the stub marker remains); `header` (the header line is not the plan's); `declarations` (the unit does not keep every public declaration of its stub, or adds one, as the pack says how to read them); `imports` (an import the pack's allowlist does not name); `marks` (a trace mark names no element of the slice, or an element of the slice that the stub requires has no mark); `pack` (a static rule of the pack, by its ID); `team` (a code-side team rule a program can check, by its ID). A model unit's marks are the comments that name the IR element they implement, in the form the pack declares.

- **Source:** decisions 0019 (the stub is the contract; `// sherpa:<id>` marks), 0021, 0022; old docs `docs/sherpa.md` §7.4 (`rules`).
- **Acceptance:**
  - `fs_gen_29_extra_public_declaration`: *Given* an answer for `lend.loans/screenModel/AddLoan` that declares one public function its stub does not, *when* the rules stage runs, *then* it fails with `gen/rules/declarations` naming the function.
  - `fs_gen_29_stub_marker_left`: *Given* an answer that keeps the stub marker, *when* the rules stage runs, *then* it fails with `gen/rules/stub-left`.

#### FS-GEN-30 A failure a repair cannot touch spends no attempt

Before any repair, the engine reads the failure. When the format, lint or build stage fails and every problem names a file and none of those files is a model unit of the IR being generated, the IR stops with `gen/outside-units` (naming the stage and the files) and no attempt is spent. When a tool cannot be started, exceeds its timeout, or has no answer in the tool recording, the IR stops with `gen/tool` (naming the command) and no attempt is spent: such a failure is the machine's, not the code's. A problem that names no file, and any failure of the test stage, lets the repair go on.

- **Source:** decision 0054 ("Triage before repair"; the incident of step 1, which triage could not stop); new: tool failures are told apart from code failures.
- **Acceptance:**
  - `fs_gen_30_build_error_in_template_stops`: *Given* a recording in which the domain's build fails with one error in a template unit, *when* `lend.domain` is generated, *then* it stops with `gen/outside-units`, the stage `build`, and the call log has no repair call.
  - `fs_gen_30_unanswered_tool_stops`: *Given* a recording with no answer for the Android build, *when* `generate` runs, *then* it stops with `gen/tool`, exits 1 and makes no repair call.

#### FS-GEN-31 The repair loop and its tools

When a check fails and the failure is the code's, the engine starts a repair session for the IR on that target, with the implementer, and these tools only: read a file of `generated/<target>/` other than a person unit (a person unit reads as its stub); write the body of a model unit of this IR that is not a person unit; ask for a check; report a spec gap; report a test defect. Any other path, a write to a program unit, a test, the lock, `native/`, `.sherpa/` or another IR's unit is refused to the model with `gen/repair/refused` and counts as nothing. The session has no shell, no network, and at most `limits.implementerTurns` turns. Each check asked for is an attempt; a session that ends without asking is checked by the engine, which counts as one. The run log records which unit each repair wrote ([11-models.md](11-models.md)), and the lock's `repairs` the attempts that the standing body took.

- **Source:** decision 0021 ("Repair"); decision 0073 (repair writes are recorded); old docs `docs/sherpa.md` §7.4.
- **Acceptance:**
  - `fs_gen_31_write_outside_units_is_refused`: *Given* a repair session in which the model writes a test unit of `lend.loans`, *when* the tool call is handled, *then* it is refused with `gen/repair/refused` and the file is unchanged.
  - `fs_gen_31_session_without_check_is_checked`: *Given* a session that writes a unit and ends without asking for a check, *when* it ends, *then* the engine runs the check and counts one attempt.

#### FS-GEN-32 Repair bounds end in a person, never in a stop

The implementer has `limits.implementerAttempts` attempts (3 when the configuration says nothing), then the escalation implementer has `limits.escalationAttempts` (2); each session also has `limits.implementerTurns` turns (30). The limits are the project's configuration, each at least 1, and the loop is a model-only loop of [11-models.md](11-models.md) FS-MODEL-32. When they are spent and the check still fails, the loop stops with [11-models.md](11-models.md)'s `model/bound-reached`, naming the loop `implementer`, the stage that failed last and the units involved, and the work waits for a person (exit 3): in a flow, as the question of a failure after the green light ([08-flows.md](08-flows.md)); outside one, as FS-GEN-20 says. No bound of money, tokens or calls applies.

- **Source:** decision 0021 (three and two attempts), old docs `docs/sherpa.md` §7.4 (30 turns); principle FS-PRIN-12; decision 0187.
- **Acceptance:**
  - `fs_gen_32_bounds_end_in_exit_3`: *Given* a recording in which every repair fails the build, *when* `generate` runs, *then* exactly three implementer and two escalation attempts are made, it stops with `model/bound-reached` and exits 3.
  - `fs_gen_32_limits_come_from_config`: *Given* `limits.implementerAttempts: 1` and `limits.escalationAttempts: 1`, *when* the same run happens, *then* two attempts are made in all.

#### FS-GEN-33 A spec gap or a test defect stops its IR, and what requires it

When the implementer reports a spec gap (in its first answer or as a repair tool) or a test defect, the IR stops with `gen/spec-gap` (naming the element and the implementer's words) or `gen/test-defect` (naming the test and the words). Every IR file that requires a stopped IR, directly or not, is skipped (`gen/skipped`, naming the stopped one); the other IR files go on, so one run reports every stop it can find. A stop waits for a person (exit 3) and nothing is applied (FS-GEN-20).

- **Source:** decision 0021 ("A spec gap or a test defect stops the IR; IRs that require it are skipped, the others go on"); old docs `docs/sherpa.md` §7.4.
- **Acceptance:**
  - `fs_gen_33_gap_skips_dependents_only`: *Given* a recording in which the implementer reports a spec gap for `lend.loan-store`, *when* `generate` runs, *then* `lend.loan-store` stops with `gen/spec-gap`, `lend.loans`, `lend.friends` and `lend.app` are `gen/skipped`, `lend.reminders` is generated, and the exit is 3.

#### FS-GEN-34 Minimal-diff: a stale unit starts from its previous file

A stale model unit is written from its previous file: its body as it stands in the project when the generation starts (committed, so available on every machine). The implementer is told to change only what the change of the slice requires. After the checks pass, the engine compares, region by region between trace marks, the new body with the previous one, and the slice with the slice of the version the lock entry names (read from its frozen copy); each region that changed although its element's part of the slice did not is reported in the generation report as `gen/minimal-diff`. The report is advice for whoever reviews the code; it does not fail the run, except for a person's seed (FS-GEN-37).

- **Source:** decisions 0020 ("Minimal-diff mode"), 0035 (the previous file), 0090; new: the previous file and the previous slice come from committed files, not from a machine cache (0035's limit).
- **Acceptance:**
  - `fs_gen_34_previous_file_is_in_the_call`: *Given* a new frozen `lend.loans` changing one guard of AddLoan, *when* its state holder is written, *then* the call holds the previous body, on a clean clone as on the original machine.
  - `fs_gen_34_unrelated_region_change_is_reported`: *Given* an answer that also rewrites the region of an unchanged transition, *when* the checks pass, *then* the report lists `gen/minimal-diff` for that region and the run applies.

#### FS-GEN-35 The generation report

Each generation that applies writes `.sherpa/reports/generate-<target>.yaml`, a committed record: per IR, its outcome (`unchanged`, `generated`, `stopped` with the stop's rule ID, `skipped`); per unit that changed, its state before, how its bytes came (`program`, `restamped`, `cache`, `implementer`, `repair`, `escalation`, `revalidated`, `person`, `renewed`, `removed`), the attempts it took and the model that wrote it; and the minimal-diff advice. It holds no time and no duration (those are in the run log), so a generation that changes nothing leaves it as it is. A run that applies nothing returns the same content as its result and writes no report.

- **Source:** old docs `docs/sherpa.md` §7.4 (`.sherpa/reports/generate-<target>.yaml`); decision 0054 (durations go to the run log); principle FS-PRIN-05.
- **Acceptance:**
  - `fs_gen_35_report_has_no_time`: *Given* two generations of equal copies of Lend at different `--now`, *when* their reports are compared, *then* they are byte-identical.
  - `fs_gen_35_report_names_how_bytes_came`: *Given* a generation with one cached unit and one repaired unit, *when* the report is read, *then* the first says `cache` and the second `repair` with its attempts.

### Code people keep

#### FS-GEN-36 A person unit is recorded beside the lock

A person unit is a model unit, not a test, whose bytes a person wrote and adopted ([08-flows.md](08-flows.md)). It has a lock entry with `origin: person` and its `rung` (`seed` or `unit`), and an entry in `.sherpa/units/<target>.yaml` with: the path, the unit, the IR and version, the rung, the reason (for a `unit`: `pack-gap`, `model-capability`, `platform-quirk` or `neutral`), the owner, the hash of the body, the act that adopted it, the key it was last checked under, its status (`current`, `stale`, `escalated`), the count of `keep` decisions, and the events that renewed it. Its canonical copy is `.sherpa/units/<target>/files/<path>`. A person unit whose body, record, act or canonical copy do not agree is `edited`. A template, data or test unit can never be a person unit.

- **Source:** decision 0090 ("The record"); old docs `docs/sherpa.md` §2.7, §6.9; principle FS-PRIN-11 (the act replaces a mandatory signature).
- **Acceptance:**
  - `fs_gen_36_adopted_unit_is_recorded`: *Given* E09's adoption of the iOS due-badge view text, *when* the lock and `.sherpa/units/ios.yaml` are read, *then* both name the file, the lock says `origin: person` and `rung: unit`, and the canonical copy has the file's bytes.
  - `fs_gen_36_record_mismatch_is_edited`: *Given* the same unit with its canonical copy changed on disk, *when* drift runs, *then* the file is `edited`.

#### FS-GEN-37 Programs renew a person unit; a failure escalates

Generation never writes over a person unit and costs no call for it while its key is unchanged. When its key changes (`needs-revalidation`), its IR's check runs on its bytes: when it passes, the lock's `validatedUnder` and the record's key move (renewed, no act); when it fails, a **seed** gives way to the IR: the implementer writes the unit in minimal-diff from the seed, and if a region changed outside the changed elements the IR stops with the escalation `outside`, otherwise the unit becomes the engine's and the record is retired. A failing **unit** escalates with `contract`: the implementer writes a proposal from the person's bytes, which is checked in the staging tree and kept under `.sherpa/units/<target>/proposals/<path>`. A unit the plan no longer has escalates with `gone` (FS-GEN-26). An escalation (`gen/escalation` with its kind) stops its IR and waits for a person (exit 3); the answers (keep, accept, adapt) and their limits are in [08-flows.md](08-flows.md).

- **Source:** decision 0090 ("In `generate`", "The decision"); decision 0187 (escalations inside a flow are flow questions); new: `gone`.
- **Acceptance:**
  - `fs_gen_37_unchanged_person_unit_costs_nothing`: *Given* Lend after E09, *when* `generate` runs with a provider that refuses every call, *then* it exits 0 and the adopted file keeps its bytes.
  - `fs_gen_37_passing_person_unit_is_renewed`: *Given* a new frozen `lend.loans` that changes the unit's slice and a recording in which the check passes, *when* `generate` runs, *then* the file keeps its bytes, its key moves in the lock and the record, and no act is recorded.
  - `fs_gen_37_failing_unit_escalates`: *Given* the same change and a recording in which the check fails, *when* `generate` runs, *then* a proposal is written in the staging tree, the IR stops with `gen/escalation` `contract` and the exit is 3.

#### FS-GEN-38 Person bytes are out of every model's reach

No model role reads a person unit's bytes or `.sherpa/units/`, except the implementer when it writes from a seed or a proposal from a unit (FS-GEN-37). A context of any other role that holds one of their paths or bodies is refused before the call (`gen/person-context`, exit 5). In a repair session a person unit reads as its stub and is not writable (FS-GEN-31).

- **Source:** decision 0090 ("Invariants").
- **Acceptance:**
  - `fs_gen_38_writer_context_is_refused`: *Given* a reviser context assembled with the path of the adopted unit, *when* the call is to be made, *then* it is refused with `gen/person-context` and no call is made.

### Cold generation and the cold proof

#### FS-GEN-39 Cold generation writes from nothing and changes nothing

`generate.cold {target}` writes every model unit of the target again from the IR alone, in a copy of the project that is thrown away: no unit cache, no call cache read or written, no previous file, no reuse; person units are written as engine units. It reports per IR whether the check passed and with how many attempts. It changes no file of the project; only the run log records the calls and their cost. It answers whether the frozen IR suffices for a model today.

- **Source:** decision 0045 (`generate --cold`); old docs `docs/sherpa.md` §7.5.
- **Acceptance:**
  - `fs_gen_39_cold_leaves_the_project`: *Given* Lend generated and a recording answering every unit, *when* `generate.cold` runs on iOS, *then* the project is byte-identical before and after (the run log aside), and the call log shows one first-writing call per model unit and no cache hit.

#### FS-GEN-40 The cold proof chooses the units where behaviour lives

The cold proof chooses, among the model units of a target whose declaration the pack marks as holding behaviour ([10-packs.md](10-packs.md)), `n` units (3 by default): first those whose standing bodies took repairs, by the lock's `repairs`, most first; then those with the longest slice in canonical JSON; ties by unit ID. Each choice carries its reason. A person may name the units instead; a named unit that is not eligible is refused (`gen/cold/not-eligible`, exit 5). The choice depends on committed records only, so every clone chooses alike.

- **Source:** decision 0073 (`coldUnits`); observed behaviour (ts-oracle-2 `src/core/generate/cold.ts`: the kinds machine, state holder, use case that calls a port, and view were named in the engine; repairs were counted from run logs); new: the pack marks the kinds and the count is in the lock.
- **Acceptance:**
  - `fs_gen_40_repaired_units_first`: *Given* Lend's lock where `lend.loans/screenModel/AddLoan` has `repairs: 2` and no other unit has repairs, *when* the cold proof's choice is computed with `n: 3`, *then* AddLoan is first and the two others are the longest eligible slices.
  - `fs_gen_40_ineligible_unit_is_refused`: *Given* a unit of a declaration the pack does not mark, *when* it is named for the cold proof, *then* it is refused with `gen/cold/not-eligible`.

#### FS-GEN-41 The cold proof holds when each chosen unit passes on its first writing

`generate.coldProof {target, k?, n? | units?}` runs `k` times (3 by default), each on a fresh copy of the project: the chosen units are written from nothing as in cold generation, with one implementer call each and no repair; every other unit stays as it is. The proof **holds** when every run's check passes for every IR of a chosen unit. A chosen unit's outcome in a run is its IR's check, so every chosen unit of an IR whose check failed is reported failed in that run (amended in M4, 2026-12-17). It writes `.sherpa/reports/cold-proof-<target>.yaml`, a committed record with the choice and its reasons and, per run, each chosen unit's outcome and the stage that failed if one did, with no time; nothing else of the project changes. It exits 0 when the proof holds, 1 when it does not.

- **Source:** decision 0073 (`coldProof`, `k` runs, no repair); old docs `docs/sherpa.md` §7.5 (k = 3, D2).
- **Acceptance:**
  - `fs_gen_41_holds_with_three_runs`: *Given* Lend and a recording answering each chosen unit with code that passes, *when* the cold proof runs with defaults, *then* three runs each make three calls, the report says it holds, the exit is 0, and only the report changed in the project.
  - `fs_gen_41_one_failure_breaks_it`: *Given* a recording whose second run answers one chosen unit with code that fails its tests, *when* the cold proof runs, *then* it does not hold, names that run, unit and stage, and exits 1.

### Replay

#### FS-GEN-42 Replay computes what generation would do, and passes only on nothing

`replay` is a read that, with no model, no tool and no write, reports: per target, the files `generate` would write (a program unit whose bytes differ, a header to restamp, a stub to put in place, the lock if its text would differ), remove, call a model for (a model unit not `current` or `person`), and check again (`revalidate`, `needs-revalidation`); drift (FS-GEN-17); the replay of every draft's chain ([02-ir.md](02-ir.md) FS-IR-76); and the check of every stored oracle ([04-semantics.md](04-semantics.md) FS-SEM-40). It exits 0 only when every list is empty, nothing drifted, every chain replays and every oracle holds; otherwise 1, each difference as `replay/difference` with its kind and path.

- **Source:** decision 0071 (`replayCheck`); old docs `docs/sherpa.md` §1.2 (D1); principles FS-PRIN-06, FS-PRIN-13.
- **Acceptance:**
  - `fs_gen_42_one_byte_off_is_a_write`: *Given* Lend with one byte of a template unit changed, *when* `replay` runs, *then* it lists that file as a write and as drift, and exits 1.
  - `fs_gen_42_changed_stub_is_a_call`: *Given* the iOS pack with a changed stub template, *when* `replay` runs, *then* it lists every unit of that declaration as a call, and exits 1, with no call made.
  - `fs_gen_42_quiet_after_generate`: *Given* Lend just generated, *when* `replay` runs, *then* it exits 0 and the project is byte-identical before and after.

#### FS-GEN-43 A clean clone replays

A fresh clone of a project, with no machine file (no unit cache, no call cache, no build products), replays clean when the committed project was generated and committed whole: generation is decided by committed files only (the frozen copies, the stored oracles, the packs, the configuration, the locks, the trees, the person records). The reference app's CI job clones it into an empty folder and runs `ir check`, `drift` and `replay` there; it installs no toolchain of a target and calls no model.

- **Source:** decision 0071 (the CI job on a second clone); plan §4.6 (the sample job); principle FS-PRIN-06; E12 of [16-reference-app.md](16-reference-app.md).
- **Acceptance:**
  - `fs_gen_43_clean_clone_replays`: *Given* `examples/lend` cloned into an empty folder, *when* `replay` runs with a provider that refuses every call, *then* it exits 0 with zero calls and the clone is byte-identical before and after.
  - `fs_gen_43_clone_generate_is_quiet`: *Given* the same clone, *when* `generate` runs on both targets with a provider that refuses every call and an empty tool recording, *then* it exits 0 and `git status` is clean.

### Robustness

#### FS-GEN-44 Generation resumes, and a cancel applies nothing

A generation stopped at any point (a model call, a tool run, a file write in the staging copy, the apply) leaves the project untouched or applied whole ([01-records.md](01-records.md) FS-REC-17). Run again, it reaches the result an unstopped run reaches: a call answered before the stop is answered from the call cache, a body that passed its checks from the unit cache, and nothing is paid twice. A generation cancelled by a person or a client ends with exit 4, applies nothing, and keeps the caches it filled.

- **Source:** decisions 0182 (everything resumes), 0196 (cancellable runs); principle FS-PRIN-14; plan §4.3.
- **Acceptance:**
  - `fs_gen_44_kill_at_each_failpoint_reaches_the_same_end`: *Given* E01's generation of both targets and its uninterrupted end, *when* it is killed at each failpoint in turn and run again, *then* each end equals the reference end and the call log counts no call twice.
  - `fs_gen_44_cancel_applies_nothing`: *Given* a generation in its repair loop, *when* it is cancelled, *then* it exits 4, the project is byte-identical to before, and the calls made are in the call cache.

## Deliberate differences

- **Generation reads frozen copies.** The old engine generated from working files with `status: frozen`, so opening a draft of a file took its units out of the plan (reported `stale`) until it was frozen again. The new plan reads the highest frozen version from its frozen copy, so an open draft changes nothing (FS-GEN-02). Reason: frozen copies exist for every version ([02-ir.md](02-ir.md)), and code of an approved version should not look stale because work started on the next.
- **Targets come from the configuration,** not from frozen compositions with a fallback to every pack (FS-GEN-03). Reason: one source of targets ([13-targets-release.md](13-targets-release.md)); a project without a composition still knows its targets.
- **The engine ignores no folder by itself.** The old drift skipped `build`, `DerivedData` and every dot-folder in engine code; now only names the pack declares are ignored (FS-GEN-01). Reason: the engine names no platform (FS-PRIN-17); build products go to `.sherpa/cache/build/`.
- **Collisions and paths outside the tree are refused** (`gen/path-collision`, `gen/path-outside`). Reason: the old engine let a later unit silently overwrite an earlier one at the same path.
- **One key built from its halves.** The old model key kept its pre-M6a value beside the two halves so old caches and `--reuse` stayed valid (0045 "Rejected"); the new key is the hash of the two halves (FS-GEN-10). Reason: no old cache exists (0206).
- **Test data carry no provenance** instead of being written with `version` and `irHash` and having those left out of the hash (FS-GEN-08). Reason: what is in the file is what is hashed; no special case in the body hash.
- **The lock** restarts at `format: 1`, with purpose-tagged hashes, `key` (was `input`), an `origin` on every entry, `provenance` grouped and `repairs` recorded; a lock of the old engine is refused, with no migration (FS-GEN-13, FS-GEN-14). Reason: 0206, OD-30; `repairs` lets the cold proof choose from committed records.
- **A new state `new`** separates a unit never generated from a `stale` one (FS-GEN-16). Reason: the old drift turned a missing file with no entry into `stale` with a special message; one state, one meaning.
- **Generation applies all or nothing,** through a staging copy, also outside a flow. The old engine wrote into the tree as it went and left failed work on disk as `edited` for a person (0020), and a stale unit's stub stood in the project between runs (0035). Now a failed generation changes nothing; paid work survives in the caches (FS-GEN-20). Reason: 0180's transactional apply, extended to every generation; no "partly generated" tree exists.
- **No `.sherpa/cache/previous/`.** The previous file is the body committed in the project, and the previous slice comes from the frozen copy the lock names (FS-GEN-34). Reason: 0035's limit (on another machine the implementer started from the stub alone) disappears.
- **Tool failures are not repaired** (`gen/tool`, FS-GEN-30). Reason: 0054's incident: an environment failure spent two model calls; the old triage could not tell it apart.
- **Person units are never removed silently** (escalation `gone`, FS-GEN-26, FS-GEN-37), and `--reuse` skips them (FS-GEN-24). Reason: 0090's invariant that a person's code is not rewritten without a record; 0090 listed the reuse gap as a limit.
- **The cold proof's choice** reads the lock's `repairs` instead of run logs (machine files), and the eligible kinds are marked by the pack instead of named in the engine (FS-GEN-40). Reason: gate-like results come from committed records (FS-REC-18); the engine names no unit kind of a pack.
- **The generation report has no time** and is written only when a run applies (FS-GEN-35). Reason: unchanged inputs mean zero diff (FS-PRIN-05); durations live in the run log (0054).
- **Repair bounds end in a person** (exit 3) and are the project's configuration; no bound of cost exists (FS-GEN-32). Reason: FS-PRIN-12, CR-1 OQ-3.
- **Signed person-unit records** become act-bound records, signed only when the project signs (FS-GEN-36). Reason: P-D, FS-PRIN-11.
- **Replay also checks the stored oracles** (FS-GEN-42). Reason: a clean clone must show every derived file it trusts is what the engine computes; the old replay left oracles to G3 and G4.

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-B review); each is now part of the rules above.

- **Q-GEN-1** May `generate` outside a flow call the implementer? It writes code for versions a person already approved, but no green light covers that run, and what it needs from a person cannot be a flow question. **Recommendation:** yes, as FS-GEN-20 says: it runs in a staging copy and applies all or nothing; when a person is needed (a gap, a spent bound, an escalation) it applies nothing, exits 3 naming what stopped, and the person settles it by starting a flow ([08-flows.md](08-flows.md)). G3 verdicts bound to a code hash that moved are void until a flow runs G3 again ([07-gates.md](07-gates.md)). Cited by FS-GEN-20, FS-GEN-32, FS-GEN-33, FS-GEN-37.
- **Q-GEN-2** One version per IR per target (the highest frozen), or one per composition that needs it? Two compositions pinned to different versions of one feature would need both. **Recommendation:** one per target; a composition out of range waits (`gen/waiting`) until a new version of it requires the newer provider. Cited by FS-GEN-02.
- **Q-GEN-3** Should `drift` exit 1 on `stale`, `revalidate` and `new` as well? **Recommendation:** no; exit 1 only on `edited`, `missing` and `unknown`, so a commit of an IR change before its generation is not blocked (0030); G4 fails on all of them. Cited by FS-GEN-17, FS-GEN-19.
- **Q-GEN-4** Keep the repair bounds 3 / 2 / 30 turns as configuration defaults? **Recommendation:** keep them (measured in M2–M6), as `limits.implementerAttempts`, `limits.escalationAttempts` and `limits.implementerTurns` in `.sherpa/config.yaml`, each at least 1. Cited by FS-GEN-32.
- **Q-GEN-5** Keep the cold proof's defaults (k = 3 runs, n = 3 units) and its "no repair" rule? **Recommendation:** keep both; a unit that needs a repair to pass cold is evidence the IR is not sufficient, which is what D2 asks. Cited by FS-GEN-40, FS-GEN-41.
- **Q-GEN-6** Should `drift --restore` remove `unknown` files? **Recommendation:** no; removing a file the engine never wrote may lose a person's work, so it is named and left; a person removes it. Cited by FS-GEN-18.
- **Q-GEN-7** Where does the cap on person units per IR and target (old `limits.personUnits`, 2, with `hand cap`) live, and does it stay? It caps code people keep, not questions or cost. **Recommendation:** keep it as a layer condition of G4 in [07-gates.md](07-gates.md), with the act that raises it in [08-flows.md](08-flows.md); generation does not enforce it. No rule here cites it.
- **Q-GEN-8** Should revalidation also run G3's verifier on the checklist entries that changed (asked by the D3 brief, not built in 0045)? **Recommendation:** no; revalidation runs the program stages only, and G3's own layers decide on the code hash ([07-gates.md](07-gates.md)). Cited by FS-GEN-25.
- **Q-GEN-9** *Answered by [10-packs.md](10-packs.md) FS-PACK-21:* the pack declares read rules for public declarations and for the trace mark (`mark`). A pack that declares none makes the report say those rules were not checked; they never pass silently.
- **Q-GEN-10** *Answered by [10-packs.md](10-packs.md) FS-PACK-42 (raised in M4 and closed there):* a hook's body is the file named after the hook in the folder the pack's `hooks.dir` renders for the feature; the code hash takes those files and no other.

