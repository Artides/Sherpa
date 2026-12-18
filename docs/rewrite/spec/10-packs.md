# 10 Packs (`PACK`)

## Purpose

A pack is the data that holds everything the engine knows about one platform: how IR types and names are spelled, which files a target's code is made of and how each is written, how the platform's tools are run and how their output is read, which settings and tools a target needs, and how an app or a library is delivered. This file defines pack format 1.0: the manifest, templates and the scope they read, the units a pack declares, the rules for reading code and tool output, settings and pinned tools, and recipes, the declarative steps that replace the old scripts. The engine gains only generic mechanisms from it and never a platform word ([FS-PRIN-17](00-principles.md)).

## Concepts

- **Target:** a name of the project's configuration for one platform (`^[a-z][a-z0-9-]*$`), such as `ios` or `android`. Exactly one pack serves a target, and the pack names it.
- **Pack:** a folder of data for one target: a manifest and the files it names. The **engine's packs** ship with the engine; the **installed pack** is the project's copy at `.sherpa/packs/<target>/` ([01-records.md](01-records.md)), the only one generation reads.
- **Manifest:** the file `pack.yaml` at the root of a pack, in format `sherpa: "1.0"`.
- **Pack hash:** the value hash (purpose `pack/1`, [FS-REC-13](01-records.md)) of the sorted list of every file of the pack with its path and the SHA-256 of its bytes.
- **Template:** a text file of the pack in the template language (FS-PACK-07), rendered with a scope.
- **Template scope** (scope): the typed, documented data a template sees, projected from the project snapshot, the pack and committed records (FS-PACK-08).
- **Filter:** a generic function a template applies to a value (`pascal`, `native`, …), whose behaviour may depend on the pack's data, never on a platform the engine knows.
- **Unit declaration:** an entry of the manifest saying which file is made, from what, where, and by which writer. A **unit**, a **unit key**, the **lock**, drift and the repair loop are defined in [09-generation.md](09-generation.md); this file says only what a pack declares about them.
- **Writer:** who makes a unit's bytes: `template` (the engine renders a template), `data` (the engine writes a data set it computed) or `model` (the implementer writes it from a stub, [11-models.md](11-models.md)).
- **Stub:** a template that renders the declarations of a model unit with no behaviour.
- **Read rules:** the regular expressions with named groups by which the engine reads the target's code and its tools' output (decision 0024).
- **Setting:** a value a recipe or a template needs, declared by the pack with a **scope** (`identity`, `project`, `machine`, `person`, `secret`). Where values live and how they are resolved is [13-targets-release.md](13-targets-release.md).
- **Pinned tool:** a program the pack names by version, URL and SHA-256, which the engine fetches into the person's cache.
- **Recipe:** a named list of declarative **steps** the engine runs to do something with the platform's tools (build, test, read what a product declares, package, check signing material). A recipe is called by its **role**, which fixes its inputs and the type of its **result**.
- **Program:** an external executable a step runs (a platform tool, `curl`, `sh`), always with an argument list and never through a shell.
- **Work folder:** `.sherpa/cache/build/<target>/` ([01-records.md](01-records.md)), the machine folder where recipes may write.
- **Tool recording:** the recorded answers of programs that tests use instead of real tools ([FS-PRIN-19](00-principles.md)).
- **Recipe place:** the place of a CEL expression inside a recipe, with its own scope (FS-PACK-32). CEL itself is the profile of [03-expressions.md](03-expressions.md).
- **Platform words and names:** the words and patterns a pack declares as belonging to its platform, which the neutral IR must not contain ([FS-IR-81](02-ir.md)).

Words used as in [README.md](README.md): person, engine, model, tool, project, act.

## Rules

### The pack and its place

#### FS-PACK-01 A pack is a folder of data with one manifest

A pack is a folder with `pack.yaml` at its root. The manifest has the format key `sherpa: "1.0"`, the `target` it serves, its `version` (semantic versioning), a `title` and a `language` (the names a person and the diagrams read, [15-diagrams.md](15-diagrams.md)), `platform`, a map of named values the pack's templates and floors read (minimum OS versions, tool versions), and `release.buildMax`, the largest build number the target's store accepts (a positive integer, read by [13-targets-release.md](13-targets-release.md) FS-REL-26). A file or folder whose name starts with `.` is not part of the pack: it is not read, hashed or reported. Every other file the pack uses is named from the manifest by a path relative to the pack's root: templates, stubs, schemas (the mark schema), code rules, architecture rules, skills, the checklist, static files recipes copy, and POSIX shell scripts (FS-PACK-36). A path that leaves the pack's folder (`..`, an absolute path, a symbolic link out of it) is `pack/path-outside`. A file of the pack that the manifest does not reach, directly or through a template's include, is reported as `pack/unused-file` (a warning) and enters the pack hash all the same. A manifest whose format is not `"1.0"` is refused with `pack/format`: there is no reading of older packs.

- **Source:** old docs `docs/packs.md` (layout, manifest table); plan §3.9; decision 0206 point 3 (no compatibility); `release.buildMax` (SP-C, 2026-12-17: Q-REL-2 of [13-targets-release.md](13-targets-release.md)).
- **Acceptance:**
  - `fs_pack_01_old_format_is_refused`: *Given* a pack whose manifest says `sherpa: "0.1"`, *when* it is loaded, *then* it reports `pack/format` and is not used.
  - `fs_pack_01_path_outside_the_pack_is_refused`: *Given* a unit whose template is `../other/Port.tpl`, *when* the pack is loaded, *then* it reports `pack/path-outside` at that value.
  - `fs_pack_01_build_max_must_be_positive`: *Given* a manifest with `release.buildMax: 0`, *when* it is loaded, *then* it reports `schema/minimum` at `/release/buildMax` and the pack is not used.
  - `fs_pack_01_hidden_files_are_not_part_of_the_pack`: *Given* a pack folder holding `.DS_Store` and `templates/.DS_Store`, *when* it is loaded, *then* nothing is reported and the pack's hash equals that of the same folder without them.
  - `fs_pack_01_unreached_file_warns`: *Given* a pack with `templates/Old.tpl` that no unit, lowering or include names, *when* it is loaded, *then* it reports `pack/unused-file` as a warning and the pack is used.

#### FS-PACK-02 The project uses only its installed copy

Generation, gates and recipes for a target read only the installed pack at `.sherpa/packs/<target>/`, never an engine's pack directly. The engine's packs are the folders `packs/<target>/` of the engine's repository, embedded in its binary (Q-PACK-7; the folders since M4, 2026-12-17). `pack install <target>` copies the engine's pack for that target into the project; when the folder exists it refuses (`pack/installed`, exit 5) unless the person passes `force`, and then replaces the folder whole. The engine writes under `.sherpa/packs/` only on that command: no flow step, no model and no other command writes there, and no model's context may contain an instruction to change it. A target of the configuration with no installed pack has nothing generated (generation refuses it with `gen/no-pack`, [09-generation.md](09-generation.md)) and every gate layer that needs the pack reports `pack/missing` naming the target; other targets are unaffected. `pack list` (a read) lists the engine's packs and the installed ones with their versions and pack hashes, and says for each installed pack whether it equals the engine's pack of the same target and version.

- **Source:** old docs `docs/packs.md` ("From then on the project owns it. No model role can write to it."); observed behaviour (ts-oracle-2 `src/core/workspace.ts` `loadPacks`: packs are read only from `.sherpa/packs/<name>/`; `src/core/api.ts` `packInstall`: an existing folder is refused without `--force`, then replaced whole); Q-PACK-2.
- **Acceptance:**
  - `fs_pack_02_install_refuses_an_existing_copy`: *Given* a project with `.sherpa/packs/ios/`, *when* `pack install ios` runs without `force`, *then* it exits 5 with `pack/installed` and the folder keeps its bytes.
  - `fs_pack_02_generation_reads_only_the_installed_copy`: *Given* an installed iOS pack whose `Port` template differs from the engine's, *when* the iOS target is planned, *then* the port unit's bytes come from the installed template.
  - `fs_pack_02_missing_pack_stops_only_its_target`: *Given* a project with targets `ios` and `android` and only the Android pack installed, *when* G3 runs on `lend.domain`, *then* its iOS layers report `pack/missing` and its Android layers run.
  - `fs_pack_02_no_flow_writes_a_pack`: *Given* the reference app's creation flow run to `done`, *when* the changed paths are listed, *then* none is under `.sherpa/packs/`.

#### FS-PACK-03 A pack is loaded strictly and used only when valid

The manifest and every YAML file of a pack are read with the strict reader of [02-ir.md](02-ir.md) (one plain document; no anchors, aliases, tags or duplicate keys) and validated against the pack schema, which is generated from the engine's typed model of the manifest and checked in like the IR's ([FS-IR-08](02-ir.md)); schema errors are `schema/<keyword>` at the instance's JSON Pointer. A schema-valid pack is then checked as a whole: the pack checks of this file (each rule names its IDs), and in particular every referenced file exists (`pack/missing-file`), every template and path template parses (`pack/template-syntax`), every pattern compiles (`pack/regex`), every CEL expression type-checks in its place (`pack/expr`), every setting a recipe or template names is declared (`pack/unknown-setting`), and every unit, recipe and check ID is unique (`pack/duplicate-id`). The `target` must equal the name of the folder the pack is installed in (`pack/target`). A pack with any error is not used: its target behaves as if no pack were installed, with `pack/invalid` naming the first diagnostic. `pack check <target>` is a read that reports every diagnostic of the installed pack with its file and span.

- **Source:** observed behaviour (ts-oracle-2 `src/core/workspace.ts`: a manifest that fails its schema is not loaded); plan §3.8 (schemas, diagnostics at JSON Pointers); new (whole-pack checks, `pack check`).
- **Acceptance:**
  - `fs_pack_03_duplicate_key_is_refused`: *Given* a manifest with `version` written twice, *when* it is loaded, *then* it reports `ir/yaml/duplicate-key` and the pack is not used.
  - `fs_pack_03_broken_template_makes_the_pack_invalid`: *Given* a template with an unclosed `{% for %}`, *when* the pack is loaded, *then* it reports `pack/template-syntax` with the template's path and line, and planning the target reports `pack/invalid`.
  - `fs_pack_03_target_must_match_its_folder`: *Given* a pack with `target: android` installed at `.sherpa/packs/ios/`, *when* it is loaded, *then* it reports `pack/target`.
  - `fs_pack_03_pack_check_is_a_read`: *Given* an installed pack with two errors, *when* `pack check` runs, *then* it reports both and no file of the project changes.

#### FS-PACK-04 A pack is identified by its version and its pack hash

The pack hash identifies the exact bytes of a pack; the version names it for people. Both are recorded wherever a result depends on the pack: the header of every generated source (FS-PACK-13), the lock ([09-generation.md](09-generation.md)), and the G0 fingerprint, whose `packs` group is the pack hashes of the installed packs ([12-eval.md](12-eval.md)). Which parts of a pack enter a unit key is [09-generation.md](09-generation.md)'s; it must be enough that any change of a file a unit is made from changes that unit's key, and that a change of a file no unit reads changes no key. Two installed packs with the same target and version and different pack hashes are told apart by their hashes everywhere; `pack list` reports an installed pack whose version equals an engine pack's but whose hash differs as `pack/modified` (a warning).

- **Source:** old docs `docs/packs.md` (version part of every unit key); old docs `docs/sherpa.md` §7.2, §9 (G0 groups: `packs`); plan §3.9 ("version (part of every unit key)"); new (pack hash).
- **Acceptance:**
  - `fs_pack_04_hash_ignores_file_order`: *Given* two copies of one pack written in different file orders, *when* their pack hashes are computed, *then* they are equal.
  - `fs_pack_04_edited_copy_is_reported`: *Given* an installed iOS pack at the engine's version with one edited skill file, *when* `pack list` runs, *then* the pack is reported `pack/modified`.
  - `fs_pack_04_unread_file_changes_no_key`: *Given* a generated project, *when* a skill file that no unit of the project reads is edited and the target is planned, *then* no unit key changes.

#### FS-PACK-05 Packs declare the platform's words and names

The engine has no list of platform words. Each pack declares `platform.words` (words that name its platform, its languages, frameworks and tools, compared ignoring ASCII case with the words an ID splits into) and `platform.names` (patterns of the platform's API names). The check of the neutral IR ([FS-IR-81](02-ir.md)) uses the union of the words and patterns of every engine pack and every installed pack, so that a project with one target still keeps the other platforms' words out of its IR. A word list that contains a word of fewer than three letters is `pack/word` (it would refuse ordinary IDs).

- **Source:** decision 0101 (platform words on hook IDs); old docs `docs/packs.md` (`names`); observed behaviour (ts-oracle-2 `src/core/ir/checks.ts` lines 25 and 999: the platform words and API names were lists inside the engine); plan §3.5 (a CI test greps the engine for platform words).
- **Acceptance:**
  - `fs_pack_05_words_come_from_every_pack`: *Given* a project whose only target is `ios` and a hook `composeListWarmUp`, *when* it is checked, *then* it reports `ir/ladder/platform-name`, the word `compose` coming from the engine's Android pack.
  - `fs_pack_05_engine_has_no_word_list`: *Given* the engine with a fixture pack set whose words are `zorbo` only, *when* a hook `swiftuiSaveBounce` is checked, *then* it reports nothing.
  - `fs_pack_05_short_word_is_refused`: *Given* a pack whose `platform.words` holds `ui`, *when* it is loaded, *then* it reports `pack/word`.

#### FS-PACK-06 Every pattern of a pack is RE2

Every regular expression a pack holds (read rules, code rules, hook rules, capability API patterns, setting patterns, recipe captures) is in RE2 syntax with Unicode classes as [FS-EXPR-24](03-expressions.md) defines them; named groups are written `(?<name>…)` or `(?P<name>…)`. A pattern with look-around or backreferences, or that does not compile, is `pack/regex` at the pattern when the pack is loaded. A rule of FS-PACK-21 that lacks a named group it needs is `pack/read-groups`. Matching runs in time linear in the text.

- **Source:** plan §3.7 (RE2, linear time); decision 0024 (named groups); new (one syntax for every pattern).
- **Acceptance:**
  - `fs_pack_06_lookahead_is_refused`: *Given* a `problems` pattern `warning: (?=\[)(?<message>.*)`, *when* the pack is loaded, *then* it reports `pack/regex` at that pattern.
  - `fs_pack_06_missing_group_is_refused`: *Given* a `test` pattern with a `name` group and no `result` group, *when* the pack is loaded, *then* it reports `pack/read-groups` naming `result`.

### Text from data: templates

#### FS-PACK-07 Templates are rendered strictly and purely

Templates are written in the Jinja template syntax of the engine's template library (decision 0207). Rendering is strict and pure:

- a value the scope does not have, or a member of a value that has none, is an error (`pack/template-undefined`) naming the template, the line and the expression; nothing is written for the unit;
- a block tag alone on its line leaves no line behind (blocks trim their line ends and leading whitespace);
- no automatic escaping: a template escapes with filters (FS-PACK-11);
- a template may include or import only templates of the same pack;
- a template reads nothing but its scope and the filters: no clock, no environment, no file, no random value, no network;
- output is UTF-8 with line feeds; a carriage return in the output is `pack/template-output`.

Rendering one template with one scope twice, in two processes, gives the same bytes.

- **Source:** decision 0207 (template library: strict undefined reports template, line and expression; whitespace control); plan §3.9; observed behaviour (ts-oracle-2 `src/core/generate/template.ts`: a missing value is an error; a block tag alone on its line takes the line with it).
- **Acceptance:**
  - `fs_pack_07_missing_value_names_template_line_and_expression`: *Given* a template whose line 4 prints `element.nope`, *when* the unit is rendered, *then* it fails with `pack/template-undefined` naming the template, line 4 and `element.nope`, and no file is written.
  - `fs_pack_07_block_line_leaves_no_line`: *Given* a template with `{% for op in file.operations %}` alone on its line, *when* it is rendered, *then* the output has no empty line where the tag stood.
  - `fs_pack_07_include_stays_in_the_pack`: *Given* a template that includes `/etc/hosts`, *when* the pack is loaded, *then* it reports `pack/template-syntax`.
  - `fs_pack_07_rendering_is_repeatable`: *Given* every template unit of the reference app on both targets, *when* each is rendered in two processes, *then* every pair of outputs is byte-identical.

#### FS-PACK-08 The template scope is a typed projection, documented by generation

What a template sees is defined by typed data in the engine, not by the IR's YAML: the engine projects the project snapshot into it, and serializes it to the template library. A reference of the scope, every member with its type and description, is generated from those types into `docs/pack-scope.md` and checked in CI like the IR reference. The members, by unit `from` (FS-PACK-14):

| Member | Present for | Holds |
|---|---|---|
| `pack` | every unit | the pack's `target`, `version` and `platform` values |
| `project` | every unit | the targets, whether view tests are on for this target, the IR files of the plan (ID, kind, requires) |
| `file` | units made from an IR file or its elements | the file's data in IR 1.0 terms, with each requirement's alias resolved to the provider's ID and kind |
| `element` | units made from an element | the element's data, and its path in the file; a tagged element (a type is `entity`, `value` or `enum`) is given as its variant's data, with the variant's name in `element.variant` |
| `item` | units made per language, icon role or composed feature | the language with its catalog's text of each key in that language (a key with no text there is absent; the platform shows its source-language text), the icon role with its asset, or the composed feature with its alias, its ID, the ports wired to it and its scenario IDs (amended in M4, 2026-12-17) |
| `app` | composition units | the app facts on this target ([FS-IR-60](02-ir.md)): name, languages, ports and owned modules, capabilities and data uses as lowered (FS-PACK-39), icon and launch |
| `library` | library units | the library surface ([13-targets-release.md](13-targets-release.md)) |
| `profiles` | units of a file that declares profiles | per profile, its ID, version and each input as parsed data |
| `settings` | every unit | the resolved `identity` and `project` settings of the target |
| `release`, `identity` | units marked `release` (FS-PACK-14) | the release record's version, build, identities ([13-targets-release.md](13-targets-release.md)) |
| `stamp` | every unit | what the header prints (FS-PACK-13) |

A member a unit's `from` does not provide is absent, so a template that reads it fails as FS-PACK-07 says. No member holds an IR file's version, status, `frozen` block or requirement pins: a new freeze that changes no behaviour must keep every key and every body ([09-generation.md](09-generation.md) FS-GEN-09), so the IR's version reaches a generated file only through `stamp`, in the header line (amended in M4, 2026-12-16). Annotations stay where the IR has them (`element.annotations.profiles.<id>`, `element.annotations.marks`), so a profile's lowering reads them without engine support for that profile.

- **Source:** plan §3.9 ("a documented, typed projection of the IR"); old docs `docs/packs.md` (Templates, Compositions, The app, The library); old docs `docs/profiles.md` (Limits: only `motion` had template data; inputs reached templates not at all); new (generated reference).
- **Acceptance:**
  - `fs_pack_08_reference_is_current`: *Given* the engine's scope types, *when* the scope reference is generated (`SHERPA_BLESS=1 cargo test -p sherpa-pack --test units` rewrites it; CI compares), *then* `docs/pack-scope.md` equals what the types generate.
  - `fs_pack_08_absent_member_fails`: *Given* a unit with `from: file` whose template reads `element.id`, *when* it is rendered, *then* it fails with `pack/template-undefined`.
  - `fs_pack_08_language_item_has_its_texts`: *Given* `lend.loans` with catalog columns `en` and `it`, *when* its per-language unit for `it` is planned, *then* `item.texts.close` is `Chiudi` and `item.texts.dueIn` is `Scade tra {days} giorni`.
  - `fs_pack_08_feature_item_has_its_ports_and_scenarios`: *Given* `lend.app` composing `loans`, *when* its per-feature unit for `loans` is planned, *then* `item.ports` is `store`, `reminders`, `clock` (the wiring names the feature by its alias) and `item.scenarios` starts with `lendOne`.
  - `fs_pack_08_new_profile_reaches_templates`: *Given* a project profile `haptics` with an input file and a pack lowering one of its rules, *when* the lowering template reads the input under `profiles.haptics` and an element's `annotations.profiles.haptics`, *then* it renders with no change to the engine.

#### FS-PACK-09 The scope holds values, never expressions or machine values

The scope holds no CEL text: a template writes what holds no expression, and a model writes what holds one (decision 0019). Where a template needs a value an expression fixes (the constant default of an optional port, [FS-IR-35](02-ir.md)), the scope holds the evaluated value in its wire form ([FS-EXPR-09](03-expressions.md)) and its canonical JSON spelling. The scope holds no setting of scope `machine`, `person` or `secret`, no path of the machine, no time and no value of the environment: generated code is committed and must be the same on every machine ([FS-PRIN-05](00-principles.md), [FS-PRIN-16](00-principles.md)).

- **Source:** decision 0019 (no translator from CEL; templates write what holds no expression); decision 0102 (a default is a constant a pack writes as a value); observed behaviour (ts-oracle-2 pack templates read `defaultJson`, the evaluated default as JSON); FS-PRIN-16.
- **Acceptance:**
  - `fs_pack_09_no_expression_in_the_scope`: *Given* the reference app's IR, *when* the scope of every template unit is serialized, *then* no string in it is the text of an expression of the IR.
  - `fs_pack_09_default_is_a_wire_value`: *Given* the optional port `lend.reminders` whose operation has `default: {returns: "false"}`, *when* the scope of its unit is built, *then* the operation's default `returns` is the boolean `false` and `returnsJson` is the text `false`.
  - `fs_pack_09_machine_setting_is_not_in_scope`: *Given* a template that prints `settings.destination`, a machine setting, *when* it is rendered, *then* it fails with `pack/template-undefined`.

#### FS-PACK-10 The scope has one order

Lists in the scope keep the order the IR gives them; maps are presented with their keys in ascending order by Unicode scalar value; sets the engine derives (languages, ports, capabilities, modules) are lists sorted the same way. A template that iterates over a map sees that order. Nothing in the scope depends on the order in which files were read, on a hash map's order, or on the machine.

- **Source:** plan §3.6 (every observable sort by scalar value); FS-PRIN-05; new as a rule.
- **Acceptance:**
  - `fs_pack_10_map_order_is_by_key`: *Given* a composition whose wiring lists `store` before `contacts`, *when* a template iterates `app.ports` as a map, *then* it sees `contacts` before `store`.
  - `fs_pack_10_read_order_does_not_matter`: *Given* the reference app's IR files read in two different orders, *when* every scope is built, *then* the two sets of scopes are equal as canonical JSON.

#### FS-PACK-11 Naming and escaping filters are generic and driven by pack data

The engine gives templates (and text fields of recipes, FS-PACK-30) these filters, and no other filter that knows a language:

| Filter | Result |
|---|---|
| `pascal` | the text split at every character that is not an ASCII letter or digit, each part with its first letter upper-cased, joined: `lend.loan-store` → `LendLoanStore`, `saveTapped` → `SaveTapped` |
| `camel` | `pascal` with its first letter lower-cased: `saveTapped` → `saveTapped` |
| `kebab` | each run of characters that are not ASCII letters or digits replaced by `-`, lower-cased: `lend.loan-store` → `lend-loan-store` |
| `segments(sep)` | each dot-separated segment with its non-alphanumerics removed and lower-cased, joined by `sep`: `lend.loan-store` → `lend.loanstore` or `lend/loanstore` |
| `escape` | the text in the pack's `escape` form (`{0}` replaced by the text) when it is one of the pack's `reserved` words, else the text |
| `native` | a type of the IR spelled by the pack's `types` (FS-PACK-12) |
| `literal` | the text as a string literal of the target, by the pack's `quoting`: the opening and closing delimiters and a table from character to its escape |
| `placeholder(n)` | the pack's `placeholder` form for argument `n` of a text (`{n}` replaced by `n`) |
| `json` | the value as canonical JSON ([FS-REC-08](01-records.md)) |
| `xml` | the text with `&`, `<`, `>`, `"` and `'` escaped as XML entities |
| `regex_escape` | the text with every RE2 metacharacter escaped |
| `stable_id(n)` | the first `n` hexadecimal digits of the value hash (purpose `pack-id/1`) of the filtered value and the pack's target, upper-cased: identifiers a file format needs, stable while their inputs are |

A filter applied to a value of the wrong type is `pack/template-type` at the expression.

- **Source:** decision 0024 (the names of an IR in every spelling a target needs); plan §3.9 ("Naming filters (`pascal`, `camel`, `escape`) are generic and driven by the pack's data"); observed behaviour (ts-oracle-2 `src/core/generate/view.ts`: `pascal` splits on non-alphanumerics; the slug, package and package path spellings; an ID escaped when it is reserved; `quoted` shared escapes); decision 0145 (stable identifiers from the composition and a name).
- **Acceptance:**
  - `fs_pack_11_spellings_of_an_ir_id`: *Given* `lend.loan-store`, *when* `pascal`, `kebab`, `segments(".")` and `segments("/")` are applied, *then* they give `LendLoanStore`, `lend-loan-store`, `lend.loanstore` and `lend/loanstore`.
  - `fs_pack_11_reserved_word_is_escaped`: *Given* a pack with `reserved: [default]` and `escape: "`{0}`"`, *when* `escape` is applied to `default` and to `defaults`, *then* they give `` `default` `` and `defaults`.
  - `fs_pack_11_literal_uses_the_pack_table`: *Given* a pack quoting with `"` delimiters and escapes for `\`, `"`, line feed and tab, *when* `literal` is applied to `a"b` followed by a line feed, *then* it gives `"a\"b\n"`.
  - `fs_pack_11_stable_id_is_stable`: *Given* `lend.app` and the name `appTarget`, *when* `stable_id(24)` is computed in two processes, *then* both give the same 24 upper-case hexadecimal digits, and another name gives other digits.

#### FS-PACK-12 Every type of the IR has a spelling

The manifest's `types` spells every type form of IR 1.0 ([03-expressions.md](03-expressions.md)): each primitive (`string`, `int`, `double`, `bool`, `bytes`, `timestamp`, `duration`), `unit`, `list` and `optional` with `{0}` for the item, `map` with `{0}` and `{1}`, and `named` with `{Name}` (the type's ID in `pascal`) and `{Module}` (the declaring file's ID in `pascal`); `named` is `{Name}` when absent. A manifest that lacks one of these forms is `pack/type-missing`. The spelling of a type is a function of the type and the manifest only.

A type the file names through a requirement (`alias.Name`) is spelled by its name: the filter resolves the alias through the scope's `file.requires` (FS-PACK-08) and refuses an alias the file does not require; a local name is the file's own.

- **Source:** old docs `docs/packs.md` (`types` with `{0}` and `{1}`); observed behaviour (ts-oracle-2 `src/core/generate/view.ts` `nativeType`: a missing spelling was an error at generation, a named type was its name); new (`optional`, `named`, checked at load).
- **Acceptance:**
  - `fs_pack_12_nested_type_is_spelled`: *Given* a pack with `list: "[{0}]"`, `map: "[{0}: {1}]"` and `int: Int`, *when* `map<string, list<int>>` is spelled with `string: String`, *then* it is `[String: [Int]]`.
  - `fs_pack_12_missing_form_is_refused`: *Given* a manifest whose `types` has no `optional`, *when* it is loaded, *then* it reports `pack/type-missing` naming `optional`.

#### FS-PACK-13 Generated sources carry the pack's header

The manifest's `header` is a template rendered with the scope's `stamp`: the IR's ID and version (or the project, for a project unit), the unit's ID, the first 12 hexadecimal digits of the unit key and the pack's `target@version`. Every template or model unit whose path matches the read rule `sources` (FS-PACK-21) starts with the header's line; a unit whose path does not match (JSON, property lists, data units) has none, and its identity is in the lock only. A model unit's header is written by the engine, not by the model.

- **Source:** old docs `docs/packs.md` (`header`, `{stamp}`); old docs `docs/sherpa.md` §7.2 (an example header); decision 0145 (comment-free formats carry no header; the lock keys them by content).
- **Acceptance:**
  - `fs_pack_13_source_has_the_header`: *Given* the reference app's iOS port unit for `lend.loan-store`, *when* it is written, *then* its first line is the header with `lend.loan-store@0.1.0`, the unit's ID, 12 digits of its key and the pack's `ios@<version>`.
  - `fs_pack_13_data_unit_has_no_header`: *Given* the reference app's vectors unit of `lend.loans`, *when* it is written, *then* its bytes are exactly the stored vectors without their `version` and `hash`, in canonical file form ([01-records.md](01-records.md)), so that a new version whose vectors are the same writes the same bytes (amended in M4, 2026-12-17).

### Units a pack declares

#### FS-PACK-14 A unit declaration says what, from what, where and by whom

Each entry of `units` (and of a delivery form's `units`, FS-PACK-40) has: `id` (unique in the pack); `kind` (`project`, or the IR kind it belongs to: `domain`, `port`, `feature`, `composition`); `from`; `path` (FS-PACK-16); `writer` with exactly one of `template`, `data` (FS-PACK-17) or `stub` (FS-PACK-18) matching it; and optionally `test` (it is a test), `hosted` (it lives in the app's test host, FS-PACK-41), `when` (FS-PACK-15), `gates` (the IR kinds whose G3 binds it, for a project unit; every kind when absent), `cold` (a model unit whose declaration holds behaviour and may be chosen for the cold proof, [09-generation.md](09-generation.md)) and `release` (made from the release record, outside the code hash of [07-gates.md](07-gates.md)). `from` is one of:

| `from` | One unit per |
|---|---|
| `project` | target |
| `file` | IR file of the unit's kind |
| `types`, `errors`, `lifecycles`, `useCases`, `screens` | element of that collection of the file |
| `invariants` | type of the file that has invariants |
| `languages` | language of the file's string catalog |
| `features` | feature a composition composes |
| `app.languages` | language of an app |
| `app.icons` | icon role of an app with a bound icon |

A model unit must have `from` other than `project`; a unit with `test: true` or `release: true` must not be a model unit (`pack/unit`). No model writes a test or a release unit, whatever a recipe or prompt says.

- **Source:** old docs `docs/packs.md` (Units: `from`, `writer`, `test`, `hosted`, `gates`); decision 0019 (a model never writes a test); decision 0145 (`release` units outside the G3 hash; app units never written by a model); IR 1.0 collection names ([02-ir.md](02-ir.md) Deliberate differences 11).
- **Acceptance:**
  - `fs_pack_14_model_test_is_refused`: *Given* a unit with `writer: model` and `test: true`, *when* the pack is loaded, *then* it reports `pack/unit`.
  - `fs_pack_14_one_unit_per_screen`: *Given* the unit `screenView` with `from: screens` and `lend.loans` with three screens, *when* the target is planned, *then* the plan has three `screenView` units, one per screen.
  - `fs_pack_14_unknown_from_is_refused`: *Given* a unit with `from: stateMachine`, *when* the pack is loaded, *then* it reports `schema/enum`.

#### FS-PACK-15 A unit's condition is a CEL expression over a documented record

`when` is a CEL expression of type `bool` ([03-expressions.md](03-expressions.md)) over one variable, `unit`, a record the engine computes for each planned unit and documents in `docs/pack-scope.md`: `usesWire` (the file, or a file it requires directly or not, declares a `bytes`, `timestamp` or `duration`; for a project unit, any file of the plan), `viewTests` (view tests are on for this target and the file is a feature), `hasHooks` (the feature declares hooks), `optional` (the port is optional), `hasInvariants` (the type has invariants), `delivery` (`"app"`, `"library"` or `"none"` for the composition on this target), `hasIcon`, `hasLaunchMark`, `hasPrivacy` (the app has data uses or required-reason uses on this target), and `declares` (a map from each kind the app's lowered capabilities and data declare on this target to its sorted values, FS-PACK-39). A unit whose `when` is false is not planned. `when` is type-checked when the pack is loaded (`pack/expr`); its evaluation errors make the target's plan fail with `pack/expr` naming the unit.

- **Source:** old docs `docs/packs.md` (`when: usesWire`, `viewTests`, `hasHooks`, `optional`, app and library conditions); decisions 0042, 0100, 0101, 0102, 0145; new (conditions as CEL over one record, so a new lowered kind needs no engine word).
- **Acceptance:**
  - `fs_pack_15_wire_unit_only_when_used`: *Given* a project unit with `when: unit.usesWire` and an IR that declares no wire type, *when* the target is planned, *then* the unit is absent; *and when* one domain type gains a `timestamp` field, *then* it is present.
  - `fs_pack_15_condition_on_a_lowered_kind`: *Given* an app unit with `when: '"entitlement" in unit.declares'` and a composition wiring a port whose capability lowers to an entitlement on this target, *when* the target is planned, *then* the unit is present.
  - `fs_pack_15_ill_typed_condition_is_refused`: *Given* `when: unit.optional + 1`, *when* the pack is loaded, *then* it reports `pack/expr`.

#### FS-PACK-16 A unit's path is a template inside the target's root

`path` is a template rendered with the unit's scope; the result is a path relative to `generated/<target>/`, the target's root ([01-records.md](01-records.md)), which the pack does not choose. A rendered path that is absolute, contains `..`, an empty segment or a backslash, is `gen/path-outside` ([09-generation.md](09-generation.md) FS-GEN-04), naming the unit. Two planned units with one rendered path make the plan refuse the target with `gen/path-collision` naming both ([09-generation.md](09-generation.md)), and nothing is written for it.

- **Source:** old docs `docs/packs.md` (`path` with `{Module}`, `{Id}`, `{language}`); old docs `docs/sherpa.md` §7.1; new (root fixed, path as a template, collisions named).
- **Acceptance:**
  - `fs_pack_16_path_uses_filters`: *Given* `path: "Sources/{{ file.id | pascal }}/{{ element.id | pascal }}.swift"` for the type `Loan` of `lend.domain`, *when* it is planned, *then* the unit's path is `Sources/LendDomain/Loan.swift`.
  - `fs_pack_16_escaping_path_is_refused`: *Given* a path that renders to `../native/x.swift`, *when* the target is planned, *then* it reports `gen/path-outside`.
  - `fs_pack_16_collision_is_refused`: *Given* two units whose paths both render to `Sources/LendDomain/Loan.swift`, *when* the target is planned, *then* it is refused with `gen/path-collision` naming both units and writes nothing.

#### FS-PACK-17 Data units write the engine's data sets as they are

A `data` unit names one data set the engine computes: `vectors` and `walks` (the stored oracles of the file's frozen version, [04-semantics.md](04-semantics.md)), `featureVectors` (the vectors of the composed feature, for a `features` unit), `contractCases` (the calls of a port's contract), `views` (the expected view trees, [04-semantics.md](04-semantics.md) FS-SEM-43), `api` (the library surface), and `asset` with `asset: <icon role>` (the bytes of a bound PNG asset). JSON data sets are written as canonical JSON ([FS-REC-08](01-records.md)); an asset is written as its bytes. A template never rewrites a data set, and a test unit reads it at run time.

- **Source:** old docs `docs/packs.md` (`writer: data` and its data names); decision 0019 (the engine copies the frozen vectors into the test bundle); decisions 0100, 0145, 0151.
- **Acceptance:**
  - `fs_pack_17_vectors_are_copied_byte_for_byte`: *Given* `lend.loans` 0.1.0 frozen with stored vectors, *when* its vectors unit is written on both targets, *then* both files equal the stored oracle without its `version` and `hash`, in canonical file form, as FS-PACK-13 says (amended in M4).
  - `fs_pack_17_icon_bytes_are_the_asset`: *Given* an app whose flat icon is a bound PNG asset, *when* its icon unit is written, *then* the file's SHA-256 is the asset's hash.

#### FS-PACK-18 Model units start from stubs

A model unit names a `stub`, a template that renders the declarations the unit must have, with no behaviour, and that compiles as the target's code. Every place where behaviour is missing carries the pack's stub marker, the manifest's `stubMarker` text (the engine's packs use `not implemented: generated stub`); a stub that renders no marker is `pack/stub-marker` when the unit is planned. The stub is the unit's contract in two directions: templates and tests are written against its declarations, and the public declarations the read rule `public` finds in the model's file must be exactly those it finds in the stub ([09-generation.md](09-generation.md) applies this). A file that still contains the marker is never accepted as a model unit's bytes.

- **Source:** old docs `docs/packs.md` (Stubs); decision 0019 (the stub is the unit's contract; a program checks the public declarations).
- **Acceptance:**
  - `fs_pack_18_stub_without_marker_is_refused`: *Given* a use-case stub whose body is complete, *when* the target is planned, *then* it reports `pack/stub-marker` for that unit.
  - `fs_pack_18_stub_and_model_public_names_compare`: *Given* the stub of `lendThing` and a model file that adds a public function, *when* the read rule `public` runs on both, *then* the model file has one declaration the stub has not.

#### FS-PACK-19 Tests print observation lines the engine reads

A pack's test units replay the engine's data sets on the generated code and print, one per line, JSON after a fixed prefix the engine reads in the output of the recipes that run tests:

| Line | Printed by | Holds |
|---|---|---|
| `SCENARIO-OBSERVED <json>` | scenario tests, after each step | `{suite, scenario, step, observed}`, `observed` holding `stack` (screen IDs, bottom first), `screen`, `state`, `fields` (the screen's fields in wire form), `derived`, `visible` (each node the state holder shows, by ID, mapped to whether it can be used; a node of a list's rows is named once) and `calls` (each call the step made, `{operation, with}` with the `returns` or `fails` the script answered); `suite` is the IR's ID or `e2e:<alias>` through a composition root (amended in M4, 2026-12-17) |
| `VIEW-LINE <json>` | view tests, after each step | `{suite, scenario, step, tree}` |
| `PORT-CONTRACT <json>` | a port's contract kit, per call | `{case, call, operation, args, result}` or the same with `error` |

The prefixes are the engine's, neutral, and the same for every pack; how they are compared is [07-gates.md](07-gates.md). Each scenario is one test whose name is the pack's read rule `testName` rendered with the scenario's ID, so the engine finds it in the tool's output. A test unit asserts nothing the engine compares (trees, observations): it prints them, so that a difference is named by the engine's rule rather than by a failed test.

- **Source:** old docs `docs/packs.md` (Tests: `test_<scenarioId>`, `SHERPA-CONTRACT`, `SHERPA-OBSERVED`); decisions 0100, 0105 (the view test no longer asserts the tree); old docs `docs/sherpa.md` §7.6 (the line table); new (`testName` declared by the pack).
- **Acceptance:**
  - `fs_pack_19_observed_lines_are_read`: *Given* a recorded test run of `lend.loans` printing one `SCENARIO-OBSERVED` line per step of `saveTimesOut`, *when* the output is read, *then* the engine has one observation per step keyed by suite, scenario and step.
  - `fs_pack_19_test_name_follows_the_pack`: *Given* `testName: "test_{{ scenario }}"` and a recorded output with `test_saveTimesOut` passed, *when* the output is read, *then* the scenario `saveTimesOut` is reported passed.

#### FS-PACK-20 A pack lowers every rule of every profile it supports

`lowering` maps a profile's lowering rule ID ([FS-IR-78](02-ir.md)) to `{template, path?}`. A rule with a `path` is a unit of its own (`from: file`) for every IR file that declares the profile; a rule without one names the template that applies it where the annotation stands, which must be the template of a unit of the pack (`pack/lowering`). An IR may use a profile on a target only when that target's pack lowers every rule the profile names ([FS-IR-79](02-ir.md), `ir/ladder/lowering`).

- **Source:** old docs `docs/profiles.md` (The pack side); old docs `docs/packs.md` (`lowering`).
- **Acceptance:**
  - `fs_pack_20_token_unit_per_file`: *Given* `motion.tokens` lowered with a path and two features that declare `motion`, *when* the target is planned, *then* each has its own tokens unit.
  - `fs_pack_20_lowering_names_a_unit_template`: *Given* `motion.route: {template: templates/Unused.tpl}` and no unit with that template, *when* the pack is loaded, *then* it reports `pack/lowering`.

### Reading code and tool output

#### FS-PACK-21 The read rules say how code and tools are read

The `read` block holds, as RE2 patterns with named groups (FS-PACK-06), everything the engine needs to read the target's code and its tools' output:

| Entry | Matches | Groups |
|---|---|---|
| `sources` | the path of a source file: it carries the header and code rules apply to it | — |
| `problems` | a line of tool output that reports a problem; a list, the first that matches a line wins | `message`, optional `file`, `line` |
| `test`, `passed` | the line that reports one test, and the `result` of a passed test | `name`, `result` |
| `testName` | (a template, not a pattern) the test name of a scenario | — |
| `public` | a declaration other files can use | `kind`, `name` |
| `import` | an import | `module` |
| `moduleImport` | (a template) how the code of another IR file is imported | — |
| `dependency`, `dependencyFiles` | a dependency, in files whose path matches | `name` |
| `factory` | (a template rendering a pattern) the factory a module people own must export | — |
| `mark` | the trace mark a model puts above the code of each element it implements (decision 0019) | `id` |
| `comments` | the target language's comment syntax: `line`, a comment from its start to the end of its line, and `blockStart`, `blockEnd`, the opening and closing of a block comment; G3's judges read code with every comment removed except lines `mark` matches ([07-gates.md](07-gates.md) FS-GATE-42) | — |

Patterns that read code run on each line of a file; patterns that read tool output run on each line of the combined output of the recipe's program runs. A pattern that matches without a required group reports nothing for that line. A template entry is rendered with the names it is given and must compile as a pattern after rendering (`pack/regex`).

- **Source:** decision 0024 (the whole decision); decision 0144 (`factory`); old docs `docs/packs.md` (Reading the target); `comments` (SP-C, 2026-12-17: Q-GATE-8 of [07-gates.md](07-gates.md); S5-04).
- **Acceptance:**
  - `fs_pack_21_first_problem_pattern_wins`: *Given* two `problems` patterns that both match one line of a recorded build output, *when* the output is read, *then* the problem is reported once, with the first pattern's groups.
  - `fs_pack_21_comments_are_removed_but_marks_kept`: *Given* a Kotlin-like fixture file with a line comment, a block comment over three lines and a trace mark, *when* it is read for a G3 judge, *then* both comments are absent, the trace mark and every code line are present.
  - `fs_pack_21_public_declarations_are_found`: *Given* a Kotlin-like fixture file with three lines matching `public` and one indented private helper, *when* it is read, *then* three declarations are found with their kind and name.
  - `fs_pack_21_factory_template_is_rendered`: *Given* `factory: 'public\s+func\s+make{{ port | pascal | regex_escape }}\s*\('` and the port `lend.loan-store`, *when* it is rendered, *then* the pattern matches `public func makeLoanStore(environment:`.

#### FS-PACK-22 Architecture rules say what each kind of unit may import

The architecture file maps each model unit kind to the modules it may import besides the modules of the IR files its own file requires (spelled by `moduleImport`). An import found by the read rule `import` is allowed when it equals an allowed module or lies below one: allowing `a.b` allows `a.b.c`, not `a.bc`. The check of model units against it is G3's ([07-gates.md](07-gates.md)); the pack says only the table, and a kind the table names that no unit has is `pack/architecture`.

- **Source:** old docs `docs/packs.md` (Rules and skills: `architecture.yaml`); decision 0024 (by prefix).
- **Acceptance:**
  - `fs_pack_22_prefix_is_by_segment`: *Given* `screenModel: [kotlinx.coroutines]`, *when* `kotlinx.coroutines.flow` and `kotlinx.coroutinesx` are checked, *then* the first is allowed and the second is not.
  - `fs_pack_22_required_ir_module_is_allowed`: *Given* `lend.loans` requiring `lend.domain`, *when* its use case imports the domain's module as `moduleImport` spells it, *then* the import is allowed.

#### FS-PACK-23 Dependencies come from an allowlist

`dependencies` lists `{name, version}` of every package a generated build file may name. Every name the read rule `dependency` finds in a generated file matching `dependencyFiles` must be on the list, or on the extra list of the delivery form that wrote the file (FS-PACK-40); otherwise G3 reports `deps/allowlist` ([07-gates.md](07-gates.md)). When the pattern also has a `version` group, the version found must equal the listed version (`deps/version`, Q-PACK-6).

- **Source:** old docs `docs/packs.md` (`dependencies`); decision 0152 (the form's extra dependencies); Q-PACK-6.
- **Acceptance:**
  - `fs_pack_23_unlisted_dependency_is_found`: *Given* a generated build file naming `com.example:extra`, not on the list, *when* G3 reads it, *then* it reports `deps/allowlist` naming it.

#### FS-PACK-24 Code rules are statements with patterns that must not match

A code rules file lists `{id, statement, pattern, units?}`. The pattern runs on the whole text of each model unit (of the kinds `units` names, every kind when absent) with `^` and `$` at line boundaries; a match is a violation at its line, reported by the rule's ID before any build ([09-generation.md](09-generation.md), [07-gates.md](07-gates.md)). The statements are given to the implementer as the rules it writes under ([11-models.md](11-models.md)). Rule IDs are unique across the pack (`pack/duplicate-id`).

- **Source:** old docs `docs/packs.md` (`rules/code.yaml`); `docs/rewrite/inputs/packs/ios/rules/code.yaml`, `.../android/rules/code.yaml`.
- **Acceptance:**
  - `fs_pack_24_violation_has_its_line`: *Given* a rule whose pattern is `\btry!` and a model file with `try!` on line 12, *when* the rules run, *then* the rule's ID is reported at line 12.
  - `fs_pack_24_rule_limited_to_kinds`: *Given* a rule with `units: [screenView]`, *when* a use-case file matches its pattern, *then* nothing is reported.

#### FS-PACK-25 Skills are guides given to models by kind and condition

`skills` lists the guides a pack gives models: each `{id, file, roles, kinds?, when?}`, where `roles` names model roles ([11-models.md](11-models.md)), `kinds` the unit kinds it is for (every kind when absent), and `when` a CEL condition over the unit's condition record (FS-PACK-15). A model unit is given exactly the guides whose role, kind and condition match it, in the order the manifest lists them, and every guide it is given is part of what the unit depends on ([09-generation.md](09-generation.md)); a guide it is not given is not. The checklist lists `{id, topic, units, statement}`: statements that are true of good code, each one a quote from a file can disprove, checked by the verifier one per call ([07-gates.md](07-gates.md)).

- **Source:** old docs `docs/packs.md` (Guides for the implementer; `skills/checklist.yaml`); decisions 0042 (wire guide only where used), 0101 (hooks guide for screens with hooks), 0109 (guide per kind); new (one declaration instead of names fixed by the engine).
- **Acceptance:**
  - `fs_pack_25_wire_guide_only_where_used`: *Given* a guide with `when: unit.usesWire`, another with `when: '!unit.usesWire'`, and the reference app's use cases, *when* their inputs are listed, *then* each use case has exactly the guide whose condition holds on its record (amended in M4: every use case of the reference app uses a wire type).
  - `fs_pack_25_kind_guide`: *Given* a guide with `kinds: [screenView]`, *when* the inputs of a `screenModel` unit are listed, *then* the guide is not among them.

### Settings and tools

#### FS-PACK-26 A pack declares every setting it uses

`settings` declares each field a recipe or template uses: `scope` (`identity`, `project`, `machine`, `person`, `secret`), `type` (`string`, `enum` with `values`, `bool`, `path`, `file`, `secret`), `group` (`build`, `release`, `publish`), `description`, and optionally `pattern` (a full-match RE2 pattern), `perEnvironment`, `unique`, `default` (not for `secret`), `from` (places a value is looked for, `env:<NAME>` or a path under the home folder), `provide: tool` (the pinned tool of the same name provides it) and `flag` (a short option the CLI shows). `type: secret` holds exactly for `scope: secret` (`pack/setting`). `environments` maps the engine's two environments, `debug` and `release`, to the pack's names for them. A recipe or template naming an undeclared field is `pack/unknown-setting`. Where values live, their resolution order and how a person sets them are [13-targets-release.md](13-targets-release.md); a pack only declares.

- **Source:** decision 0141; old docs `docs/packs.md` (Settings and tools); old docs `docs/sherpa.md` §8.1.
- **Acceptance:**
  - `fs_pack_26_secret_with_default_is_refused`: *Given* a setting `keyPassword` with `scope: secret` and a `default`, *when* the pack is loaded, *then* it reports `pack/setting`.
  - `fs_pack_26_undeclared_setting_is_refused`: *Given* a recipe argument `{{ settings.simulator }}` and no setting `simulator`, *when* the pack is loaded, *then* it reports `pack/unknown-setting`.

#### FS-PACK-27 A secret reaches a program only through its environment

A secret setting may appear in a pack in exactly one place: as the value of an environment variable of a `run` step, written `{secret: <field>}`. Anywhere else (an argument, a working folder, a text field, a template, a CEL expression, an emitted result) it is `pack/secret-out-of-env` when the pack is loaded, and no recipe of the pack runs. A secret is resolved from its reference only when the step runs, is given to that program's environment only, and is registered with the redactor so that its value appears in no output the engine keeps, logs or sends ([11-models.md](11-models.md), [FS-PRIN-16](00-principles.md)).

- **Source:** decision 0141 (`{secret:<field>}` in `env`; `pack/secret-in-argv`); old docs `docs/packs.md` (The adapter); FS-PRIN-16; new (every place other than `env` is refused).
- **Acceptance:**
  - `fs_pack_27_secret_in_an_argument_is_refused`: *Given* a step whose argument is `{{ settings.keystorePassword }}`, *when* the pack is loaded, *then* it reports `pack/secret-out-of-env`.
  - `fs_pack_27_secret_only_in_the_environment`: *Given* a recipe whose step has `env: {STORE_PASSWORD: {secret: keystorePassword}}` and a secret reference whose value is a known string, *when* it runs against a recording, *then* the recorded call and the run log show `<secret>` for the variable and never the string, and output that echoes the string is kept as `****`; *and when* the same step runs a real `sh` that prints the variable, *then* the program received the string (its kept output is `****`). (Amended in M4, 2026-12-16: a recording is a kept file, so FS-PRIN-16 keeps the value out of it.)

#### FS-PACK-28 Pinned tools are fetched once and checked

`tools.<name>` pins a program: `version`, `url` (a template with `{{ version }}`), `sha256` and `program` (its path inside the unpacked archive). When a recipe needs a setting with `provide: tool` and no value is set for it, the engine looks for the program in the person's cache (`$SHERPA_CACHE` or `~/.cache/sherpa`); if it is not there it downloads the archive, refuses it unless its SHA-256 is the pinned one (`tool/hash`, nothing unpacked), unpacks it into a temporary folder of the cache and moves it into place in one step, so a half-done download is never taken for a tool. A value set for the setting wins over the pin. The download is a run of `curl` and the unpacking a run of `tar`, both through the engine's tool runner, so the engine holds no network code of its own; a download or unpacking that fails, or an archive without the program, is `tool/fetch`, and nothing is put in place. Under a tool recording no download happens: the fetch is answered by the recording or fails with `tool/unrecorded` ([FS-PRIN-19](00-principles.md)) (amended in M4). `tools ensure <target>` fetches every pinned tool ahead.

- **Source:** decision 0082; decision 0141 (Tools); old docs `docs/sherpa.md` §7.6 (Strumenti).
- **Acceptance:**
  - `fs_pack_28_fetched_tool_is_checked_and_put_in_place`: *Given* recordings of the download and the unpacking, *when* the tool is ensured, *then* its program is in the cache's tool folder and no temporary folder is left.
  - `fs_pack_28_unanswered_fetch_is_unrecorded`: *Given* no recording, *when* the tool is ensured, *then* it fails with `tool/unrecorded`.
  - `fs_pack_28_wrong_hash_is_refused`: *Given* a recorded download whose bytes have another SHA-256, *when* the tool is ensured, *then* it fails with `tool/hash` and nothing is under the cache's tool folder.
  - `fs_pack_28_cached_tool_is_not_fetched`: *Given* the pinned tool already unpacked in the cache, *when* a recipe needs it, *then* no download is made and the cached program is used.
  - `fs_pack_28_set_value_wins`: *Given* a machine value for the setting, *when* a recipe needs it, *then* that value is used and the cache is not read.

### Recipes

#### FS-PACK-29 Every command of a pack is a recipe called by its role

Everything the engine does with a platform's tools is a recipe of the pack, a list of declarative steps (FS-PACK-30 to FS-PACK-35); the engine names roles and the shape of their results, never a tool. A pack declares `recipes.<id>: {role, steps}`; a role may have at most one recipe in the pack and one per delivery form. The roles, who calls them and what they return:

| Role | Called by | Result |
|---|---|---|
| `format`, `lint` | generation and G3, with `files` | problems (read rules) |
| `build`, `test`, `testHooks` | G3, for one IR file | problems; test results and observation lines |
| `contract` | G3, for a port's module people own | problems; contract lines |
| `app.build`, `app.release` | G4, for a composition delivered as an app | problems |
| `app.declared`, `library.declared` | G4, on a built product | facts `{kind, value}` |
| `app.viewTests`, `app.viewTestsHooks` | G3, hosted view tests of one feature | problems; test results and view lines |
| `library.build`, `library.stage`, `library.consumer`, `library.override` | G3 and G4, for a composition delivered as a library | problems; contract lines for `override` |
| `app.package`, `library.package` | G5 | one artifact `{path, kind, checksum?}` |
| `app.launch` | `run`, for a person to look at; never a gate | none |
| `check` (each of `release.checks`, `library.checks`) | G5 | `{ok, message?, value?, fingerprint?, expires?}` |

A gate that needs a role the pack has no recipe for reports the gate's own rule for it ([07-gates.md](07-gates.md)); a recipe with a role not in this table is `pack/unknown-role`.

- **Source:** plan §3.9 ("Recipes replace scripts"), Q5; old docs `docs/packs.md` (`adapter`, `deliver.app.adapter`, `deliver.library.adapter`, `release.checks`); decisions 0101, 0109, 0145, 0147, 0154.
- **Acceptance:**
  - `fs_pack_29_unknown_role_is_refused`: *Given* a recipe with `role: deploy`, *when* the pack is loaded, *then* it reports `pack/unknown-role`.
  - `fs_pack_29_one_recipe_per_role`: *Given* two recipes with `role: build`, *when* the pack is loaded, *then* it reports `pack/duplicate-id` naming the role.

#### FS-PACK-30 A run step starts a program with no shell

A `run` step has `program` (a name looked up on the `PATH` of the engine's process, or a path), `args` (a list whose items are text templates, one argument each, or `{spread: <CEL list<string>>}`, zero or more arguments), and optionally `cwd` (a text template; `root` when absent), `env` (variables whose values are text templates or `{secret: <field>}`), `timeoutSeconds` (900 when absent), `ok` (the exit codes that count as success; `[0]` when absent) and `capture` (FS-PACK-31). The program is started directly with that argument list: no shell reads it, and no text is split into arguments. Text templates are rendered with the recipe's scope (FS-PACK-32) under the rules of FS-PACK-07. A program that cannot start, exits with a code not in `ok`, or outlives its timeout (it is then killed) ends the recipe as failed (`recipe/exit`, `recipe/start`, `recipe/timeout`) with the step's ID; a `{secret: <field>}` with no resolved value is `recipe/secret`, and the program does not start. A cancel stops the running program and ends the recipe as cancelled (exit 4). Every run is written to the run log ([11-models.md](11-models.md)) with its program, arguments, folder, exit and duration, secrets redacted.

- **Source:** old docs `docs/packs.md` (The adapter: "a program and its arguments, no shell"; `{files}` one argument each); old docs `docs/sherpa.md` §7.6 (default timeout 900 s); decision 0196 (every run answered from recordings and logged; cancel names the program); observed behaviour (ts-oracle-2 `src/core/generate/adapter.ts`: `cwd` defaults to the root; `{files}` alone becomes one argument per file); plan §3.9.
- **Acceptance:**
  - `fs_pack_30_spread_gives_one_argument_per_file`: *Given* a `lint` recipe with `args: [lint, {spread: files}]` and three files with spaces in their names, *when* it runs against a recording, *then* the recorded call has four arguments, the three paths unsplit.
  - `fs_pack_30_exit_not_ok_fails`: *Given* a step with `ok: [0, 1]` and a recorded exit 2, *when* it runs, *then* the recipe fails with `recipe/exit` naming the step; *and given* a recorded exit 1, *then* it goes on.
  - `fs_pack_30_timeout_kills`: *Given* a step with `timeoutSeconds: 1` and a stand-in program that sleeps, *when* it runs, *then* the program is killed and the recipe fails with `recipe/timeout`.

#### FS-PACK-31 Captures parse what a step produced

A `capture` on a `run` step (from `stdout`, `stderr` or `both`), or a `read` step (a file, by a text template path), binds the content under a name `as` with a parser:

| `parse` | Type of the bound value |
|---|---|
| `text` | `string` |
| `lines` | `list<string>`, without line ends |
| `regex` (with `pattern`) | `list<map<string, string>>`: one map per match, from group name to the text matched; a group that did not take part is `""` |
| `json` | `json` (FS-PACK-32) |
| `jsonl` | `list<json>`, one value per non-empty line |
| `plist` | `json`: the XML or binary property-list format, dates as RFC 3339 strings, data as base64 strings |
| `xml` | `json`: each element as `{name, attributes, children, text}`, where names keep the prefix the document gives their namespace (`android:name`) and `text` is the element's own text, its direct text children joined and trimmed; with `elements: <name>`, the list of every element of that name at any depth in document order; a document type declaration is refused (`recipe/parse`) |

Input that the parser cannot read (not UTF-8 for a text parser, invalid JSON, a malformed property list or XML) fails the recipe with `recipe/parse` naming the step. A read of a missing file fails with `recipe/missing-file` unless the step says `optional: true`, which then binds the name to an empty map, so `has(name.field)` is false for every field and `size(name) == 0` (an optional read is always of type `json`; amended in M4, 2026-12-16, because CEL's `has()` takes a field, not a bare name).

- **Source:** plan §3.9 ("capture and parse (`json`, `plist`, `xml`, `lines`, `regex`)"); the old scripts (`docs/rewrite/inputs/packs/*/scripts/`): what they read from property lists, manifests, tool output and `release.properties`; new (`text`, `jsonl`, the XML mapping).
- **Acceptance:**
  - `fs_pack_31_regex_capture_gives_every_match`: *Given* a recorded output with two lines `SHA256: AB:CD` and `SHA256: EF:01` and `pattern: 'SHA256:\s*(?<sha>[0-9A-F:]+)'`, *when* it is captured, *then* the value is `[{"sha": "AB:CD"}, {"sha": "EF:01"}]`.
  - `fs_pack_31_binary_plist_reads`: *Given* a binary property list with a string, an array and a date, *when* it is read with `parse: plist`, *then* the value is the JSON with the date in RFC 3339.
  - `fs_pack_31_xml_elements_at_any_depth`: *Given* a manifest fixture with three `uses-permission` elements at two depths, *when* it is read with `parse: xml, elements: uses-permission`, *then* the value lists the three in document order with their attributes.
  - `fs_pack_31_invalid_json_fails`: *Given* a capture with `parse: json` and recorded output `{oops`, *when* it runs, *then* the recipe fails with `recipe/parse` naming the step.

#### FS-PACK-32 Logic in a recipe is CEL over its own scope

`when` (on any step: the step runs only when it is true), `let` (bind a name to a value), `require` (`{that, message}`: when false, the recipe fails with `recipe/require` and the pack's message), `each` (`{in, as, steps}`: run the nested steps once per item of a list, in order) and the values of `emit` are CEL expressions in the recipe place. The recipe place is the profile of [03-expressions.md](03-expressions.md) with these differences, which hold only here (Q-PACK-1):

- its scope is: `root`, `work`, `pack`, `project`, `target`, `environment` (`"debug"` or `"release"`), `settings` (a `map<string, string>` of the non-secret settings the recipe names, resolved), the role's inputs (`subject` with the IR file or composition the call is about: its ID, kind, version and the names a recipe needs; `files` for `format` and `lint`; `form` for delivery; `hostOnly`, FS-PACK-41), every name bound by `let`, `capture`, `read`, `files` and `scan` steps before it, and the item of each enclosing `each`;
- values parsed from JSON, property lists and XML have the type `json`: an object is read as a `map<string, json>`, an array as a `list<json>`, and a string, number, boolean or null as itself; a use that does not fit the value's actual kind is the evaluation error `expr/eval-type` at that sub-expression;
- maps iterate in ascending key order ([FS-EXPR-26](03-expressions.md)), and the refusal of `expr/map-order` does not apply, because no recipe result depends on an order the pack did not write.

Names are bound once in a recipe (`pack/expr` on a second binding). An evaluation error fails the recipe with `recipe/eval`, its kind and span. A recipe's CEL sees no secret, no clock and no environment variable.

- **Source:** plan §3.9 ("evaluate CEL over captured values for `emit`, `require` and `when`, loop over a list"); `docs/rewrite/spec/03-expressions.md` (the profile); new (the recipe place and `json`).
- **Acceptance:**
  - `fs_pack_32_when_skips_a_step`: *Given* a step with `when: form == "xcframework"` and `form` `"spm"`, *when* the recipe runs against a recording, *then* the step's program is not called.
  - `fs_pack_32_require_fails_with_the_pack_message`: *Given* `require: {that: 'size(found) > 0', message: "no built product"}` and an empty `found`, *when* the recipe runs, *then* it fails with `recipe/require` and the message `no built product`.
  - `fs_pack_32_json_kind_mismatch_is_an_evaluation_error`: *Given* a captured plist whose `UIBackgroundModes` is a string and `each: {in: info.UIBackgroundModes, …}`, *when* the recipe runs, *then* it fails with `recipe/eval` of kind `expr/eval-type`.
  - `fs_pack_32_secret_is_not_in_scope`: *Given* a `let` whose value reads `settings.keystorePassword`, a secret, *when* the pack is loaded, *then* it reports `pack/secret-out-of-env`.
  - `fs_pack_32_a_name_is_bound_once`: *Given* two `let` steps binding `x`, *when* the recipe runs, *then* it is refused with `pack/expr` naming `x` before any step runs.

The whole recipe, the recipes it calls included, is checked before its first step runs: an expression that does not check, a name bound twice or an `emit` of the wrong shape refuses it with no step run (M4).

#### FS-PACK-33 File steps read the project and write only the work folder

Besides `run`, `read` and the logic steps, a recipe has these file steps; each path is a text template, and every path is resolved and refused unless it is inside one of the roots it may touch:

| Step | Does | May read | May write |
|---|---|---|---|
| `files: {in, glob, as}` | binds the sorted list of paths under `in` matching the glob (`**` any depth) | root, work, pack, `native/`, the project | — |
| `scan: {in, for, as}` | binds the sorted sub-list of the literal texts `for` that occur as bytes in any file under `in` | same | — |
| `copy: {from, to}` | copies a file or a folder whole, replacing `to` | same | work |
| `remove: {path}` | removes a file or a folder | — | work |
| `write: {path, text}` | writes a text (a template, or a pack file through `file`) | — | work |

The work folder is `.sherpa/cache/build/<target>/` ([01-records.md](01-records.md)); the pack is the installed copy `.sherpa/packs/<target>/`. A relative path is resolved from the root, and `.` and `..` are resolved before the check, without reading the disk; `files`, `scan` and `copy` never follow a symbolic link. A path outside its allowed roots is `recipe/outside` and the recipe fails before touching it; the same check is made when the pack is loaded wherever the path is constant (`pack/path-outside`). Lists are sorted by Unicode scalar value; `files` binds absolute paths, and `files` or `scan` of a folder that does not exist binds `[]`. A file operation the system refuses is `recipe/io` (a missing source `recipe/missing-file`). A recipe never writes under `generated/`, `native/`, `.sherpa/` outside the work folder, or the pack; a program a step runs writes where its own arguments say, and a recipe that gives a program a path to write outside the work folder is the pack's error that review catches ([FS-PRIN-04](00-principles.md) still makes any change under `generated/` drift).

- **Source:** the old scripts: the library scripts stage modules into the build folder, copy the consumer app, find a merged manifest at any depth and remove earlier staging; the declared script scans every file of a product for host-only names (decision 0109); new (the write boundary).
- **Acceptance:**
  - `fs_pack_33_write_outside_work_is_refused`: *Given* a `copy` whose `to` renders to `{{ root }}/Library`, *when* the recipe runs, *then* it fails with `recipe/outside` and nothing is copied.
  - `fs_pack_33_scan_finds_literals`: *Given* a folder whose one binary file contains the bytes of `hostOnlyName`, *when* `scan` runs for `[hostOnlyName, otherName]`, *then* it binds `["hostOnlyName"]`.
  - `fs_pack_33_files_are_sorted`: *Given* three matching files created in reverse order, *when* `files` runs, *then* it binds them in ascending path order.

#### FS-PACK-34 Recipes compose; a recipe fails as a whole

A `call: <recipe id>` step runs another recipe of the same pack with the same scope, and its bindings become the caller's; a call cycle is `pack/recipe-cycle`. A `fail: {message}` step ends the recipe as failed with `recipe/fail`. A recipe ends at its first failure; steps after it do not run, and the emitted values up to that point are kept with the failure for the gate's packet. A step may have an `id`, which the engine uses in every diagnostic about it; otherwise its position (`steps/3/each/steps/0`) is used. A recipe runs its steps one after the other; steps never run in parallel.

- **Source:** the old library scripts (one script, one step each, sharing `stage` between `consumer` and `override`); new.
- **Acceptance:**
  - `fs_pack_34_call_cycle_is_refused`: *Given* recipes `a` calling `b` and `b` calling `a`, *when* the pack is loaded, *then* it reports `pack/recipe-cycle`.
  - `fs_pack_34_failure_stops_the_recipe`: *Given* a recipe whose second of four steps fails, *when* it runs, *then* steps three and four do not run and the failure names step two.
  - `fs_pack_34_a_call_shares_its_bindings`: *Given* `consumer` calling `stage`, which binds `staged`, *when* `consumer` runs, *then* its next step reads `staged`.

#### FS-PACK-35 A recipe's result is typed by its role

`emit` adds to the result of the role (FS-PACK-29): for facts, each `emit: {kind, value}` adds one fact (both CEL strings); for a check, `emit` sets `ok`, `message`, `value`, `fingerprint`, `expires` (an RFC 3339 date); for a package, `emit: {artifact: {path, kind, checksum?}}` sets the one artifact. A list field gathers every emit in order; a single field emitted twice is `recipe/result`. When the recipe ends without failure, its result is checked against the role's type: a missing required field (a check's `ok`, a package's artifact), or a value of the wrong type, is `recipe/result`. Facts are compared as a set of `(kind, value)` pairs; their order is not observable. For roles whose result is problems, tests or lines, the engine reads the combined output of the recipe's runs with the read rules (FS-PACK-21) and the line prefixes (FS-PACK-19); a recipe of those roles emits nothing.

- **Source:** plan §3.9 (`emit`); old docs `docs/sherpa.md` §7.6 (the lines `SHERPA-DECLARED`, `SHERPA-CHECK`, `SHERPA-ARTIFACT` and who read them); the old scripts' outputs; new (typed results instead of printed lines).
- **Acceptance:**
  - `fs_pack_35_check_without_ok_fails`: *Given* a `check` recipe that emits only `message`, *when* it runs, *then* its result is `recipe/result`.
  - `fs_pack_35_emit_in_an_output_role_is_refused`: *Given* a `build` recipe with an `emit`, *when* it runs, *then* it is refused with `recipe/result` and no program runs.
  - `fs_pack_35_facts_are_a_set`: *Given* two runs of a `declared` recipe that emit the same facts in different orders, *when* G4 compares each with the expected facts, *then* both give the same findings.

#### FS-PACK-36 Real code is a POSIX shell script run as a program

When a step needs code that steps cannot express, the pack ships a POSIX shell script under `scripts/` and a `run` step runs it with `program: sh` and the script's pack path as first argument. A file of the pack that a step starts as a program must be such a script: its first line is `#!/bin/sh` and it is under `scripts/` (`pack/script-kind` otherwise). The engine bundles no interpreter, and no placeholder names the program that runs the engine. A script receives secrets only through its environment, as any program (FS-PACK-27).

- **Source:** plan §3.9 ("If a step ever needs real code, the pack ships a POSIX shell script run as a program; no interpreter is bundled"); plan §5 M4 ("no `.mjs`, no `{node}`"); risk G-6.
- **Acceptance:**
  - `fs_pack_36_other_script_is_refused`: *Given* a step whose program is `{{ pack }}/scripts/declared.mjs`, *when* the pack is loaded, *then* it reports `pack/script-kind`.
  - `fs_pack_36_shell_script_runs_as_a_program`: *Given* a step `program: sh` with `{{ pack }}/scripts/stage.sh` as first argument, *when* it runs against a recording, *then* the recorded call is the program `sh` with the script's path and the step's other arguments.

#### FS-PACK-37 In tests, every program of a recipe is answered from a recording

Under a tool recording ([FS-PRIN-19](00-principles.md)), each `run` step is answered by the recording: its exit, its output and the files it wrote (paths relative to the work folder or the root, written by the engine before the step's capture reads them). A step the recording does not answer fails with `tool/unrecorded`, and no real program starts. File and logic steps run for real on the test's copy. In a recording and in the run log, the project's root, the work folder and the person's cache are written as `{root}`, `{work}` and `{cache}`, so one recording answers in any copy of a project. Answers match on program, arguments, folder, environment and time limit exactly; a secret's variable is recorded as `<secret>` and its value is never written to a recording or the run log, nor compared. A recording's files are base64 (decision 0209); a recorded file whose path does not start with `{root}`, `{work}` or `{cache}`, or that resolves outside them, is `recipe/outside`. Every secret's value is replaced by `****` in the output and captures the engine keeps (FS-PACK-27).

- **Source:** decision 0190 and observed behaviour (ts-oracle-2 `src/core/generate/scripted-tools.ts`: a program with no answer fails, nothing real runs; answers carry files; the root written `{root}`); decision 0196; plan §5 M4 ("recipes run against tool recordings").
- **Acceptance:**
  - `fs_pack_37_unrecorded_program_fails`: *Given* a recording with no answer for the `app.release` recipe's step, *when* G4 runs, *then* the step fails with `tool/unrecorded` and no real program was started.
  - `fs_pack_37_recorded_files_are_placed`: *Given* a recorded answer of the release build that writes the product's property list under `{work}`, *when* the `app.declared` recipe runs after it, *then* its `read` step parses that file.
  - `fs_pack_37_recording_moves_between_copies`: *Given* a recording made in one copy of the reference app, *when* the same recipes run in a second copy at another path, *then* every step is answered.

> **Note 2026-12-18 (M10): the CLI host's record mode.** `SHERPA_TOOLS_RECORD=<file>` runs the real programs and appends each call with its outcome to the file (JSON Lines of `Recording`); `SHERPA_TOOLS` and `SHERPA_TOOLS_RECORD` together refuse to start the host. Machine values are written as placeholders, in the call and in its standard output and error: `{root}` (the project as given), `{home}` (`$HOME`), `{settings}` (the settings folder), `{machine:<target>.<field>}` (each text value of three characters or more of the settings folder's `machine.yaml`, then of the project's machine file) and `{env:NAME}` for `DEVELOPER_DIR`, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `JAVA_HOME` and `GRADLE_USER_HOME`; a call's own `{work}` and `{cache}` stay as the recipe wrote them. Each file changed under the call's `{work}` or `{cache}` is kept as `files` up to 1 MiB; a larger one is named in `skipped`. Replay (`SHERPA_TOOLS`) matches a call by writing the replaying machine's values into the recorded call's placeholders, and the incoming call's own `{root}`, `{work}` and `{cache}`, before comparing, and writes them into the answered output. A portable call carries its places (never serialised, never compared), so the real runner writes `{root}`, `{work}` and `{cache}` back as paths; before, a real run received the placeholders literally.

#### FS-PACK-38 Every old script is expressible as a recipe

Each of the twelve scripts of the old packs maps to the generic mechanisms of this file, which is the proof that recipes can replace them (risk G-6). The engine's packs are rewritten in M4 with one recipe per row, and none uses a script unless the row says so.

| Old script | What it did | Mechanisms |
|---|---|---|
| iOS `declared` | facts of a built app: name, ID, version, build, usage keys, background modes, privacy data and reasons, host-only names, a placeholder icon | `read` (`plist`) of the product's property list and privacy manifest, `files`, `scan` with `hostOnly`, `each`, `emit` facts |
| Android `declared` | facts of a merged release manifest: ID, version, build, target level, permissions | `files` to find the manifest, `read` (`xml`, `elements`), `emit` facts |
| iOS `check-signing` | identities of a team in the keychain, with fingerprints | `run` with `ok` for an unreadable keychain, `capture` (`regex`), `each`, `emit` check |
| Android `check-keystore` | the upload certificate's SHA-256 and expiry; password from the environment | `files`/`require` for the keystore, `run` with `env: {secret}`, `capture` (`regex`), `let` to normalise the digest, `emit` check (Q-PACK-4 for the date) |
| `check-registry` (both) | whether a registry answers, with a token from the environment | `run` of an HTTP client with the token in `env`, `capture` of the status code, `when`, `emit` check (Q-PACK-3) |
| iOS `launch` | boot a simulator, install and start the debug app | `read` (`plist`) for the ID, `run` with `ok` for an already-booted simulator, two `run` steps |
| Android `launch` | install, read the package name, start it | `files` for the newest build tools, `run`, `capture` (`regex`), `run` |
| iOS `package` | signed archive, export, find the `.ipa` | two `run` steps, `files`, `require`, `emit` artifact |
| Android `package` | copy the bundle, sign it with passwords from the environment | `files`/`require`, `copy` into the work folder, `run` with `env: {secret}`, `emit` artifact |
| iOS `library` (build, stage, consumer, declared, override, package) | stage the package with each target's sources, build for the simulator or as XCFrameworks, build the consumer against the staged package only, read its facts, run the override tests, archive with a checksum | `read` + `capture` (`regex` over the package manifest), `each`, `copy`, `remove`, `when` on `form`, `run`, `call` for the shared staging, `emit` facts and artifact; the rewrite of the manifest for dynamic products is a template unit or a `write` of a template |
| Android `library` (same steps) | publish every module to a local repository through an init script, build the consumer against it, read its merged manifest, run its tests, publish signed | `write` of the init script from a pack file, `read` + `capture` for the included builds and the consumer's coordinates, `each` over builds, `run` with `env: {secret}`, `files`, `emit` |

- **Source:** plan §3.9 (the twelve scripts), risk G-6 ("spec lists each old script's steps first"); `docs/rewrite/inputs/packs/ios/scripts/`, `docs/rewrite/inputs/packs/android/scripts/` (read for what each must express).
- **Acceptance:**
  - `fs_pack_38_declared_recipes_give_the_old_facts`: *Given* the rewritten packs and recorded products of the reference app (an archived app with its property lists and privacy manifest; a merged release manifest), *when* each `app.declared` recipe runs, *then* its facts are those the row lists, one per value.
  - `fs_pack_38_no_script_left`: *Given* the engine's rewritten packs, *when* their files are listed, *then* no file under them is a script other than a POSIX shell script a row allows, and no recipe names the engine's own program.

### Delivery and app facts

#### FS-PACK-39 A pack lowers capabilities, data kinds and required-reason APIs

`deliver.capabilities.<capability>` and `deliver.data.<kind>` say what each neutral capability and data kind of a port ([FS-IR-37](02-ir.md)) becomes on the target: `declares`, a map from a kind the pack chooses (a usage key, a permission, a background mode, an entitlement, a privacy category) to the values the app must declare, and `apis`, patterns of the calls in code that need it. `deliver.reasons.<api>` lists a required-reason API with its `type`, `apis` patterns and the reason `codes` a mark may give. `deliver.marks` names the JSON Schema of `annotations.marks.<target>` ([FS-IR-81](02-ir.md)); `deliver.icons` names each icon role with its least size and whether it must be opaque. An entry may be `{}`; an absent entry for a capability or kind an app on the target uses is `ir/app/lowering` ([FS-IR-60](02-ir.md)). The engine compares what a product declares with these lists by kind and value, never by knowing what a kind means ([07-gates.md](07-gates.md)).

- **Source:** decision 0143; old docs `docs/packs.md` (The app: `capabilities`, `data`, `reasons`, `marks`, `icons`); new (`declares` kinds are the pack's, not a fixed set).
- **Acceptance:**
  - `fs_pack_39_missing_lowering`: *Given* the reference app wiring the contacts port on Android and an Android pack with no `contacts` capability entry, *when* `lend.app` is checked, *then* it reports `ir/app/lowering` naming the capability and the target.
  - `fs_pack_39_declared_kinds_compare_generically`: *Given* a fixture pack whose `camera` declares `{grant: [cam.use]}` and a recorded product whose facts include `{kind: grant, value: cam.use}`, *when* G4 compares them, *then* nothing is missing or extra.

#### FS-PACK-40 Delivery forms are blocks of units, recipes and rules

A pack offers a delivery form by having its block: `deliver.app` and `deliver.library` ([13-targets-release.md](13-targets-release.md) says which form a composition gets). A block holds its own `units` (template or data only, never a model: `pack/unit`), its recipes (FS-PACK-29), `implicit` (facts the platform's tools add to every product, with `*` matching any text), `ignore` (globs of the tools' own files that are never drift, matching a file or folder name at any depth, [09-generation.md](09-generation.md); the manifest may also have a top-level `ignore` that holds for the whole target), `check` (the name of G4's fifth layer), and `floors` (dated store or registry rules: `{id, after, description}` with either `platform` and `atLeast`, read from the pack's `platform` values, or `unit`, a unit that must exist; checked at G5). The library block adds `forms` (each registry form with `description` and `artifacts`; the first is the default), `settings` (merged with the pack's), `surface.<kind>` (the names each kind of surface element makes public, as text templates, each optionally with `when` over the element), `dependencies` (the extra names the form's build files may use, FS-PACK-23) and `checks`. With a library delivered on a target, the app block's units are not planned for it.

- **Source:** decisions 0145, 0146, 0151, 0152, 0154, 0156; old docs `docs/packs.md` (The app, The library).
- **Acceptance:**
  - `fs_pack_40_model_unit_in_a_form_is_refused`: *Given* a `deliver.app` unit with `writer: model`, *when* the pack is loaded, *then* it reports `pack/unit`.
  - `fs_pack_40_library_replaces_app_units`: *Given* the reference app delivered as a library on Android, *when* the target is planned, *then* no unit of `deliver.app` is in the plan and the library's are.
  - `fs_pack_40_surface_names_render`: *Given* a port surface entry `"{{ element.id | pascal }}Contract"` and `lend.loan-store`, *when* the surface is computed, *then* it names `LoanStoreContract`.

#### FS-PACK-41 A pack says how its view tests are hosted

`viewTests: {host, hostOnly}` says where the target's view tests run: `host: package` (with the other tests of the generated code) or `host: app` (in a test host of the app project, run by the `app.viewTests` recipe), and `hostOnly`, texts that only the test host may contain (a test-only API). Units with `hosted: true` are written into the test host and never among the package's tests. With `host: app`, the `app.declared` recipe receives `hostOnly` and emits a fact `{kind: host-only, value}` for each one it finds in a product; G4 refuses such a fact ([07-gates.md](07-gates.md)). With view tests off for a target, no hosted unit is planned, and the app project's units render as they do without a test host.

- **Source:** decisions 0100, 0105, 0109; old docs `docs/packs.md` (`viewTests`).
- **Acceptance:**
  - `fs_pack_41_hosted_units_only_with_view_tests`: *Given* the reference app with view tests off for iOS, *when* the iOS target is planned, *then* no hosted unit is in the plan; *and when* they are turned on, *then* each feature's hosted units are, under the test host.
  - `fs_pack_41_host_only_text_becomes_a_fact`: *Given* `hostOnly: [hostOnlyName]` and a recorded release product containing it, *when* `app.declared` runs, *then* its facts include `{kind: host-only, value: hostOnlyName}`.

#### FS-PACK-42 A pack says where hook bodies live and what they may touch

`hooks: {dir, imports, stateHolder}` declares, for neutral hooks ([FS-IR-54](02-ir.md)): `dir`, a text template of the folder of one feature's hook bodies under `native/<target>/` (one file per hook, named after it); `imports`, patterns of the modules a body may import; `stateHolder`, patterns a body must not match, because they reach the screen's state. The `testHooks` and `app.viewTestsHooks` recipes run the tests with the bodies installed. The checks of bodies against these lists, and the comparison of observations with and without them, are G3's ([07-gates.md](07-gates.md)). A `dir` that renders outside `native/<target>/` is `pack/path-outside`.

- **Source:** decision 0101; old docs `docs/packs.md` (`hooks`, `testHooks`).
- **Acceptance:**
  - `fs_pack_42_dir_stays_under_native`: *Given* `dir: "generated/{{ pack.target }}/hooks"`, *when* the pack is loaded, *then* it reports `pack/path-outside`.
  - `fs_pack_42_dir_renders_per_feature`: *Given* `dir: "native/{{ pack.target }}/hooks/{{ file.id | pascal }}"`, *when* the hooks folder of `lend.loans` on iOS is computed, *then* it is `native/ios/hooks/LendLoans`.

**Example (a recipe, abbreviated).** The Android `app.declared` recipe of the rewritten pack, as FS-PACK-38's second row expresses it:

```yaml
recipes:
  appDeclared:
    role: app.declared
    steps:
      - files: {in: "{{ root }}/app/build/intermediates", glob: "**/release/**/AndroidManifest.xml", as: found}
      - require: {that: "size(found) > 0", message: "There is no merged release manifest: the release build did not run."}
      - read: {path: "{{ found[0] }}", parse: xml, as: manifest}
      - read: {path: "{{ found[0] }}", parse: xml, elements: uses-permission, as: permissions}
      - emit: {kind: "'id'", value: "manifest.attributes['package']"}
      - emit: {kind: "'version'", value: "manifest.attributes['android:versionName']"}
      - each:
          in: permissions
          as: p
          steps:
            - emit: {kind: "'permission'", value: "p.attributes['android:name']"}
```

## Deliberate differences

1. **Format 1.0 only.** A pack in format 0.1 is refused (`pack/format`); there is no migration (decision 0206 point 3).
2. **No scripts in Node, no `{node}`.** The twelve `.mjs` scripts become recipes of declarative steps; real code, if ever needed, is a POSIX shell script run as a program (FS-PACK-29 to FS-PACK-38). Reason: plan §3.9, Q5; the engine bundles no interpreter.
3. **Adapter commands and recipes are one thing.** `adapter`, `deliver.*.adapter` and `release.checks` become recipes called by role; the config's deprecated `adapters.<target>` block is gone. Reason: one mechanism, one test path through tool recordings.
4. **Typed recipe results replace printed lines.** `SHERPA-DECLARED`, `SHERPA-CHECK` and `SHERPA-ARTIFACT` are replaced by `emit` into a result typed by role; the lines printed by generated tests (`SHERPA-OBSERVED`, `SHERPA-VIEW`, `SHERPA-CONTRACT`) stay (FS-PACK-19, FS-PACK-35). Reason: the engine runs the recipe and needs no line protocol with itself.
5. **Jinja templates, strict.** The small Mustache-like language is replaced by the Jinja syntax of the template library chosen in decision 0207 (FS-PACK-07). Reason: a maintained language with loops, conditions, macros and filters.
6. **Generic filters replace precomputed names.** The scope no longer carries `Id`, `camel`, `name`, `Module`, `Port`, `slug`, `package`, `packagePath`, `typeNative`, `outputNative`, `is<Kind>`, `xmlText`; templates apply `pascal`, `camel`, `kebab`, `segments`, `escape`, `native`, `literal`, `xml`, … (FS-PACK-11). Reason: plan §3.9; one rule per spelling, no data the engine shapes for one language.
7. **A typed, generated scope.** The scope is defined by types and documented by generation, holds no expression and no machine, person or secret value, and gives every profile's inputs and annotations to templates (FS-PACK-08, FS-PACK-09). Old templates saw a decorated copy of IR data, and only `motion` got profile data. Reason: plan §3.9; determinism; the old profile limit.
8. **Unit conditions are CEL.** The closed list `usesWire`, `viewTests`, `hasHooks`, `optional`, `hasEntitlements`, … becomes a CEL condition over one documented record whose `declares` map comes from the pack's lowering (FS-PACK-15). Reason: a new lowered kind needs no engine word.
9. **`from` names follow IR 1.0** (`file`, `lifecycles`, `languages`, `features`, …), and `root` is gone from the manifest: a target's root is always `generated/<target>` (FS-PACK-14, FS-PACK-16). Reason: the IR's renamed collections; the map of [01-records.md](01-records.md).
10. **Every pattern is RE2.** Old patterns were JavaScript regular expressions; the iOS `problems` pattern with a look-ahead must be rewritten (FS-PACK-06). Reason: linear time, one syntax with CEL's `matches`.
11. **Platform words leave the engine.** The engine's built-in lists of platform words and API names become `platform.words` and `platform.names` of each pack, used as a union (FS-PACK-05). Reason: FS-PRIN-17.
12. **`ids` and `hostIds` lists are gone.** A template computes stable identifiers with `stable_id` (FS-PACK-11). Reason: a generic filter instead of names the engine had to know per format.
13. **Secrets: only in a run step's environment.** The old rule refused a secret in arguments (`pack/secret-in-argv`); the new one refuses it everywhere but a step's `env`, including templates and CEL (`pack/secret-out-of-env`, FS-PACK-27). Reason: FS-PRIN-16 with recipes that have more places.
14. **Lowered `declares` kinds are the pack's.** The engine no longer knows `usage`, `permission`, `background`, `entitlement` or `category`; it compares facts by kind and value (FS-PACK-39). Reason: FS-PRIN-17.
15. **Guides are declared, not named by the engine.** `skills/implementer.md`, `skills/<kind>.md`, `wire.md` and `hooks.md`, given by fixed engine rules, become `skills` entries with roles, kinds and conditions (FS-PACK-25). Reason: no file name with meaning inside the engine.
16. **Test names, the stub marker, trace marks and cold-proof eligibility are the pack's.** `test_<scenarioId>`, the text `sherpa: not generated`, the `// sherpa:<id>` comment (now `not implemented: generated stub` and `// trace:<id>`, FS-PRIN-20) and the kinds eligible for the cold proof were fixed in the engine; the pack now declares `testName`, `stubMarker`, the read rule `mark` and the unit flag `cold` (FS-PACK-14, FS-PACK-18, FS-PACK-19, FS-PACK-21). Reason: a comment syntax and a unit kind are language knowledge.
17. **New checks of a whole pack** at load (`pack/template-syntax`, `pack/expr`, `pack/regex`, `pack/unknown-setting`, `pack/type-missing`, `pack/lowering`, `pack/path-outside`, …) and a read `pack check`; the old engine found most of these only when a unit was rendered or a command ran (FS-PACK-03).
18. **Pinned tools under tests come from recordings**, never from the network (FS-PACK-28).
19. **`optional` and `named` type spellings** are new, for IR 1.0's `optional<T>` and for qualified named types (FS-PACK-12).

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-B review); each is now part of the rules above.

- **Q-PACK-1 A `json` type for the recipe place.** Recipes read property lists, manifests and tool JSON whose shape no IR type describes. This file gives the recipe place a `json` type (objects as maps, arrays as lists, kind mismatches as evaluation errors) and lifts `expr/map-order` there (FS-PACK-32). It extends the closed profile of [03-expressions.md](03-expressions.md) for one place. **Recommendation:** accept, and record the recipe place in 03's table of places as its own row with these two differences, so the IR's places keep the closed profile unchanged. Blocks FS-PACK-31, FS-PACK-32.
- **Q-PACK-2 Is the installed pack a committed record or a human file?** [01-records.md](01-records.md) lists `.sherpa/packs/<target>/` as a committed record (the engine writes it); the old engine said that once installed "the project owns it", and teams may want to adjust a template. **Recommendation:** make it a human file after install, like project profiles: the engine writes it only on `pack install` (FS-PACK-02), people may edit it under git review, and the pack hash (FS-PACK-04) makes any edit visible in every key, header and G0 fingerprint; change the map's class to H with "written once by `pack install`". Blocks FS-PACK-02 and FS-PACK-04's `pack/modified`.
- **Q-PACK-3 How does a recipe check that a registry answers?** The old scripts used the HTTP client of their runtime. Options: an engine `http` step, or an HTTP client program. **Recommendation:** no engine step; the packs run `curl`, which reads the token from its environment itself (`--variable %NAME` with `--expand-header`, curl 8.3 or later, pinned as a minimum in the pack's `platform`), capturing the status code; the engine stays free of network code beyond pinned-tool downloads. Blocks FS-PACK-38's registry row.
- **Q-PACK-4 Dates printed in a tool's own format.** The keystore check printed an expiry in the tool's locale format, which CEL's `timestamp()` cannot read. Options: a `date` parser with a format string, or building RFC 3339 in CEL from regex groups (a month-name map literal) with the tool's locale fixed by its arguments. **Recommendation:** the second; no new parser, and the recipe fixes the locale explicitly. Blocks FS-PACK-38's keystore row.
- **Q-PACK-5 Should the engine parse property lists itself?** The plan lists `plist` among the parsers; a recipe could instead run the platform's converter and parse JSON. **Recommendation:** keep the engine's parser (XML and binary formats, FS-PACK-31): property lists are a documented format, recorded products can then be read on any CI machine, and a recipe needs no converter program to be recorded. Blocks FS-PACK-31's `plist` row.
- **Q-PACK-6 Does the dependency allowlist check versions?** The old engine checked names only; the list carried versions as documentation. **Recommendation:** check the version when the pack's `dependency` pattern captures one (`deps/version`), so an allowlisted package cannot drift to an unreviewed version. Blocks FS-PACK-23's last sentence.
- **Q-PACK-7 Where do the engine's packs live in a release?** Options: embedded in the `sherpa` binary, or a folder installed beside it. **Recommendation:** embedded, so one binary carries exactly the packs it was tested with and `pack install` needs no path; `pack install <target> --from <folder>` installs any other pack folder through the same checks (FS-PACK-03). Blocks FS-PACK-02's source of the copy.
