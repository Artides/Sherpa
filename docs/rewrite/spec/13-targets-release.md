# 13 Targets and release (`REL`)

## Purpose

This file says where the values a target needs live and how they are found: the project's choices, one machine's paths, one person's accounts, the app's identity, and secrets, which only ever appear as references. It then defines how people's acts are recorded and, when a project asks for it, signed with SSH keys; the release record that holds an app's identity and version; how an app or a library is delivered; G5, the release gate, with the one human approval outside flows; launching an app for a person to look at; and what may never enter the repository. Packs declare settings and recipes ([10-packs.md](10-packs.md)); this file says how the engine uses them.

## Concepts

- **Project, person, engine, tool, act:** [README.md](README.md) §Words. **Committed record, machine file, settings folder, record ID, value hash:** [01-records.md](01-records.md). **Flow, green light, packet:** [08-flows.md](08-flows.md), [07-gates.md](07-gates.md). **Pack, setting declaration, recipe, role, delivery form, floor:** [10-packs.md](10-packs.md).
- **Target:** a platform the project generates for (`ios`, `android`), named in the project's configuration and served by exactly one installed pack.
- **Environment:** `debug` or `release`; a pack maps each to its own build configuration ([FS-PACK-26](10-packs.md)).
- **Scope:** where a setting's value lives: `identity` (the release record), `project` (the repository), `machine` (one machine), `person` (one person), `secret` (a reference only).
- **Settings folder:** the person's folder outside every project, `$SHERPA_HOME` or `~/.config/sherpa/`. It holds `settings.yaml` (the person's values, secret references, the signing key's path, trusted roots, the notify command, provider connection values), `machine.yaml` (this machine's values for every project) and `projects/<project key>.yaml` (this machine's values for one project).
- **Project key:** the first 12 hex digits of the SHA-256 of the absolute path of the project's main working tree (FS-REL-09).
- **Secret reference:** `env:<NAME>`, `file:<path>` or `keychain:<service>/<account>`; never the value (FS-REL-11).
- **Identity:** the values a store or registry knows an app by (a team, an app ID, an upload certificate, library coordinates), kept in the release record.
- **Release record:** the chain `.sherpa/release/<composition>/<nnnn>.yaml` of an app's identity and released version; its last valid version is the **head** (FS-REL-23).
- **Signing mode:** `none` or `ssh`, the project's choice ([FS-PRIN-11](00-principles.md)). **Act record:** who gave an act, when, on which packet hash; with `ssh`, also its signature (FS-REL-15).
- **Approvers chain:** `.sherpa/approvers/<nnnn>.yaml`, the signed list of people whose SSH keys may sign acts of a project that signs; its **trusted root** is the hash of its first version, kept in the person's settings (FS-REL-20, FS-REL-21).
- **Delivery form:** `app` or `library`, per composition and target (FS-REL-29).
- **Library surface:** the public names a library delivers, computed from the IR by the pack's surface templates (FS-REL-32).
- **G5:** the release gate of one composition on one target and environment (FS-REL-34). **Release approval:** the one approval outside flows (the other act outside flows, a G0 acceptance, approves no artifact: FS-PRIN-08), a person's approval of a G5 packet (FS-REL-42).
- **Artifact:** the package a G5 run builds for a store or registry, with its hash (FS-REL-39).

## Rules

### Targets

#### FS-REL-01 The project's targets

`.sherpa/config.yaml` names the project's targets in `targets`, a non-empty list of distinct target names. Each must have an installed pack ([FS-PACK-02](10-packs.md)); a target without one makes every command on it report `pack/missing`, and the other targets work. A command given a target the project does not name is refused (`target/unknown`, exit 2). Generation, gates and delivery read the targets from here only; a composition's `app.targets` must be a subset of them ([02-ir.md](02-ir.md)). Adding or removing a target is a person's edit of the configuration; the engine never changes the list.

- **Source:** decision 0145 (one generated project per target); [09-generation.md](09-generation.md) (targets come from the configuration); principle FS-PRIN-03.
- **Acceptance:**
  - `fs_rel_01_unknown_target_is_usage`: *Given* Lend with targets `ios` and `android`, *when* `target.show web` is called, *then* it exits 2 with `target/unknown`.
  - `fs_rel_01_targets_come_from_config`: *Given* Lend with `targets: [ios]` only, *when* `generate` runs on every target, *then* only `generated/ios/` is planned.

> **Note 2026-12-18 (M10): one form of `targets`.** `targets` is a list of target names, in order, for every reader: generation, gates and the code side (which also read a map's keys until M10) and the release side read it alike. A `targets` written in any other form names no target, and the release side reports it as `config/targets` at `.sherpa/config.yaml` (in `check`; an act refuses it, like `settings/duplicate`). `init` writes `targets: []` (01, M9). Test: `fs_rel_01_targets_are_a_list_for_every_reader`.

#### FS-REL-02 `target.show` is a read of every resolved value

`target.show {target?, app?, env?}` is a read that lists, for each setting the target's pack declares (and, with `app`, the release record's identity fields for that composition): the resolved value, its scope, its source (FS-REL-04), its environment when it varies by environment, `override` when an environment variable supplied it, and, when no value resolves, `missing` with the exact command or variable that would set it. A secret shows its reference only, never its value, and its reference is not resolved by the read. It changes no byte and runs no tool.

- **Source:** old docs `docs/sherpa.md` §8.1 (`target show`, sources and scopes, secrets as references); decision 0141.
- **Acceptance:**
  - `fs_rel_02_show_names_source_and_scope`: *Given* Lend with a simulator set in the project's machine file and the Android keystore password set as `env:LEND_STORE_PASSWORD`, *when* `target.show` runs for both targets, *then* the simulator is shown with scope `machine` and source the project's machine file, the password as `env:LEND_STORE_PASSWORD` with no value, and the tree and settings folder are unchanged.

### Settings

#### FS-REL-03 Where each scope lives

| Scope | Where its value lives | Written by |
|---|---|---|
| `identity` | the head of the composition's release record (FS-REL-23) | `target.link` with `app`, as a new release record version (an act) |
| `project` | `.sherpa/config.yaml` under `settings.<target>` (people's), or `.sherpa/settings.yaml` under the same key (set by a command) | the person editing the configuration, or `target.link` |
| `machine` | `projects/<project key>.yaml` in the settings folder (this project on this machine), or `machine.yaml` (every project on this machine) | `target.link`, to the project's file unless `machine: all` is given |
| `person` | `settings.yaml` in the settings folder, under `targets.<target>` | `target.link` |
| `secret` | a reference in `settings.yaml` in the settings folder, under `secrets.<target>` | `target.secret` |

A project file (the configuration, `settings.yaml`, any record) never holds a machine, person or secret value; a file of the settings folder never holds an identity value. The engine writes the settings folder only on a person's command ([01-records.md](01-records.md)).

- **Source:** decision 0141 (scopes, places); old docs `docs/sherpa.md` §8.1; plan Q7 (engine-set values go to `.sherpa/settings.yaml`); [FS-REC-04](01-records.md).
- **Acceptance:**
  - `fs_rel_03_each_scope_goes_to_its_place`: *Given* Lend, *when* one value of each scope is set with `target.link` and `target.secret`, *then* each is in the place of the table, `.sherpa/config.yaml` is unchanged, and only the identity value is under `.sherpa/release/`.

#### FS-REL-04 Resolution: the first value found wins

A setting's value for a target and environment is, first found: the environment variable `SHERPA_<TARGET>_<FIELD>` (with `_<ENV>` for a value by environment), under the guards of FS-REL-05; the project's machine file; `machine.yaml` (for `machine` scope only); by scope, the release record's head (`identity`), `.sherpa/settings.yaml` then `.sherpa/config.yaml` (`project`), `settings.yaml` of the settings folder (`person`, `secret`); then the pack's `from` places in order; then the pinned tool that provides it ([FS-PACK-28](10-packs.md)); then the pack's `default` (never for `identity` or `secret`). `<TARGET>` and `<FIELD>` are written upper-case with every character that is not a letter or digit replaced by `_`. Resolution is a pure function of these places and the environment.

- **Source:** decision 0141 (the resolution order); old docs `docs/sherpa.md` §8.1.
- **Acceptance:**
  - `fs_rel_04_machine_file_beats_pack_default`: *Given* the iOS pack's `destination` with a default, and the project's machine file setting another, *when* it resolves, *then* the machine file's value is used with that source.
  - `fs_rel_04_identity_has_no_default`: *Given* Lend with no release record, *when* the iOS `team` resolves, *then* it is missing, whatever the pack says.

> **Note 2026-12-18 (M10): the values a code flow's recipes read.** M9 left the process host's code side with no recipe settings ("`recipe_settings` needs an app and an environment per call"), so staging on the real packs failed with `pack/template-undefined`. Reading: when a call runs with the code side, each installed target's settings are resolved by this rule with no app and for `debug`, and every value found that is not a secret is given to the target's recipes; `identity` fields need an app and are left out, and a missing value is left out too, so the recipe that reads it fails at staging naming it. Resolving runs no tool and writes nothing. In a tool recording these values are written as placeholders by FS-PACK-37's reading: a text value of `machine.yaml` or the project's machine file as `{machine:<target>.<field>}`, an SDK or tool path from the environment as `{env:<NAME>}`. `targets` is read as a list (FS-REL-01's reading of the same date). Test: `fs_rel_04_code_flow_reads_this_machine_settings`.

#### FS-REL-05 Values from the environment, and their two guards

An environment variable counts for a `project` setting only when the command runs with `--allow-env` (and a server started with it), and `target.show` marks it `override`: a variable left in a shell never changes generated code by itself. For an `identity` setting it counts only when `SHERPA_IDENTITY_OVERRIDE=1` is also set, it is reported as an override in every command that uses it, and G5's record layer fails while it is in effect (`release/override`). For `machine`, `person` and `secret` settings it always counts; a `secret` given this way is still a reference: the variable holds the name of another variable, a path or a keychain item in reference form.

- **Source:** decision 0141 (identity override); S0-10, OD-19 (`--allow-env` for project-scope values); old docs `docs/sherpa.md` §8.1.
- **Acceptance:**
  - `fs_rel_05_project_variable_needs_allow_env`: *Given* `SHERPA_IOS_DEVICES=ipad` in the environment, *when* `generate` runs without `--allow-env`, *then* the configuration's devices are used; *and when* it runs with `--allow-env`, *then* the variable's value is used and reported as an override.
  - `fs_rel_05_identity_override_fails_g5`: *Given* `SHERPA_IOS_TEAM` and `SHERPA_IDENTITY_OVERRIDE=1`, *when* G5 runs on `lend.app@ios`, *then* the record layer fails with `release/override`.

#### FS-REL-06 A value in the wrong place, or of no setting, is refused

A value of `machine`, `person` or `secret` scope in a project file, an `identity` value in `config.yaml`, `settings.yaml` or the settings folder, or a value in a file of the settings folder for a scope that file does not hold, is `settings/out-of-scope` at its position: `check` reports it, and a command that would use it is refused (exit 5). A value for a field no pack of the project declares is `settings/unknown`. A value that does not match the field's `type`, `values` or `pattern` is `settings/invalid`. `target.link` refuses all three before it writes (exit 5).

- **Source:** decision 0141 (`settings/out-of-scope`, `settings/unknown`); principle FS-PRIN-16; [FS-MODEL-09](11-models.md) (provider connection values are machine settings).
- **Acceptance:**
  - `fs_rel_06_simulator_in_config_is_out_of_scope`: *Given* `settings.ios.destination` in `.sherpa/config.yaml`, *when* the project is checked, *then* it reports `settings/out-of-scope` at that key.
  - `fs_rel_06_unknown_field_is_refused`: *Given* Lend, *when* `target.link ios` sets `color=blue`, *then* it exits 5 with `settings/unknown` and nothing is written.

#### FS-REL-07 Values by environment, and unique ones

A setting the pack marks `perEnvironment` has one value per environment, set as `<field>@<env>` and resolved for the environment a command runs in (`debug` unless the command says otherwise; G5 runs in `release` unless it names `debug`). A field marked `unique` must have different values in the two environments (`release/field` for an identity, `settings/invalid` otherwise). A field not marked `perEnvironment` refuses a value by environment (`settings/invalid`).

- **Source:** decision 0141 (`perEnvironment`, `unique`, `environments`); decision 0142 (`release/field`).
- **Acceptance:**
  - `fs_rel_07_same_app_id_in_both_environments_is_refused`: *Given* Lend's iOS `appId` marked `perEnvironment` and `unique`, *when* `target.link ios --app lend.app` sets the same value for `debug` and `release`, *then* it exits 5 with `release/field` and no record version is written.

#### FS-REL-08 `target.link` and `target.unlink`

`target.link {target, set: [{field, env?, value}], app?, machine?}` checks every value (FS-REL-06, FS-REL-07) and then writes each to its scope's place (FS-REL-03) in one write: project values to `.sherpa/settings.yaml` (refused when `config.yaml` already sets the key, `settings/duplicate`, [FS-REC-04](01-records.md)); machine values to the project's machine file, or `machine.yaml` with `machine: all`; person values to the settings folder's `settings.yaml`. Identity values need `app` and write the next version of that composition's release record as an act of the person (FS-REL-25); without `app` they are refused (`target/needs-app`, exit 2). A secret value is never accepted (`settings/secret-value`, exit 5; FS-REL-12). `target.unlink {target, fields, app?}` removes values the same way, an identity removal again as a new record version. Both return what was written where.

- **Source:** decisions 0141, 0142; old docs `docs/sherpa.md` §8.1 (`target link`, `target unlink`); plan Q7.
- **Acceptance:**
  - `fs_rel_08_link_writes_each_value_once`: *Given* Lend, *when* `target.link ios --app lend.app` sets `team`, `appId@debug`, `appId@release` and `signing=automatic`, *then* one new release record version holds the team and both app IDs, `.sherpa/settings.yaml` holds `signing`, and the result lists both places.
  - `fs_rel_08_identity_without_app_is_usage`: *Given* Lend, *when* `target.link ios` sets `team` without `app`, *then* it exits 2 with `target/needs-app`.

#### FS-REL-09 One machine file per project, shared by its worktrees

The project key is computed from the absolute path of the main working tree of the project's git repository (or of the project folder outside git), so every worktree of a project, including a flow's ([08-flows.md](08-flows.md)), resolves the same machine values. Moving the project to another folder starts a new machine file; nothing in the project names the key.

- **Source:** decision 0141 (`projects/<root hash>.yaml`); new: worktrees share the main tree's key ([08-flows.md](08-flows.md) worktree flows).
- **Acceptance:**
  - `fs_rel_09_worktree_uses_the_main_tree_values`: *Given* Lend with a simulator in its machine file, and E06 started in a worktree, *when* the iOS `destination` resolves in the worktree, *then* it is the main tree's value from the same file.

#### FS-REL-10 A missing value waits for a person

A command or gate layer that needs a setting with no value stops before running any tool, names each missing field with the command or variable that sets it, and exits 3: only a person can provide a value the pack gives no default for. The engine never guesses an identity, a team, a device, a key or a secret.

- **Source:** decision 0141 ("a missing value says how to set it"); principle FS-PRIN-07.
- **Acceptance:**
  - `fs_rel_10_missing_destination_waits`: *Given* Lend with no iOS `destination` anywhere, *when* `run ios` is called, *then* it exits 3 naming `destination` and the `target.link` command that sets it, and no tool ran.

### Secrets

#### FS-REL-11 A secret is a reference of three forms

A secret setting's value is a reference: `env:<NAME>` (the value of that environment variable of the engine's process); `file:<path>` (the bytes of the file, with one final line end removed; refused when the file can be read or written by anyone but its owner, `secret/file-mode`); `keychain:<service>/<account>` (an item of the operating system's credential store, read through its command-line tool by the tool runner when the secret is needed). Any other form, including a credential store the engine does not support, is `secret/reference` (exit 5). A reference that does not resolve when needed (no variable, no file, no item, the person refused the store's prompt) is `secret/unresolved` (exit 3), naming the field and the reference, never a value.

- **Source:** decision 0141 (`keychain:`, `env:`, `file:`, `file:` refused when group-readable; `secret-service:` refused as not read yet); old docs `docs/sherpa.md` §8.2; principle FS-PRIN-16.
- **Acceptance:**
  - `fs_rel_11_group_readable_file_is_refused`: *Given* `keystorePassword` set as `file:` of a file with mode 0644, *when* G5 needs it, *then* it fails with `secret/file-mode` naming the field and the path, and no recipe ran.
  - `fs_rel_11_keychain_reference_resolves_through_the_tool_runner`: *Given* `keychain:lend/store` and a tool recording answering the credential store's command with a known string, *when* the Android local check runs, *then* the recipe's environment holds the string and the run log shows `<secret>`.

#### FS-REL-12 `target.secret` records a reference, never a value

`target.secret {target, field, ref}` writes a reference to the settings folder after checking its form (FS-REL-11). Over JSON-RPC only a reference is accepted. On the command line, `--prompt` reads the value from the terminal without echo and stores it in the operating system's credential store with an empty list of trusted applications (so every later read asks the person), then records the `keychain:` reference; it is refused when standard input is not a terminal (`secret/no-terminal`, exit 2). A parameter of any method that holds a resolved secret value, or a private key's armour, is refused before anything runs (`secret/value`, exit 2).

- **Source:** decision 0141 (`--prompt`, empty trusted-app list; via RPC only `ref`); old docs `docs/sherpa.md` §8.1, §9.8 (key material in a parameter refused).
- **Acceptance:**
  - `fs_rel_12_rpc_takes_only_a_reference`: *Given* the server, *when* `target.secret` is called with `ref: "hunter2"`, *then* it exits 5 with `secret/reference` and the settings folder is unchanged.
  - `fs_rel_12_prompt_needs_a_terminal`: *Given* the CLI with standard input from a pipe, *when* `target secret android keystorePassword --prompt` runs, *then* it exits 2 with `secret/no-terminal`.

> **Note 2026-12-18 (M10): `--prompt`.** `--prompt` is the `prompt` flag of `target.secret`; `ref` becomes optional and exactly one of the two is given (else `rpc/params`). Only the command line lends a terminal: over JSON-RPC, or with standard input not a terminal, it is `secret/no-terminal` (exit 2) before anything runs. The target and field are checked first (a declared secret field, a settings folder), then the value is read with echo off, registered as a known secret (FS-REL-14), and stored in the macOS keychain as service `sherpa.<project key>`, account `<target>.<field>` (replaced when there, no trusted application), through `security -i` on standard input, so the value is never an argument of a process; then `keychain:<service>/<account>` is recorded. Nothing typed, or a store that refuses, is `secret/unresolved` (exit 3). Another system than macOS has no store the engine supports (exit 3, `secret/unresolved`, reason given). Tests use a stand-in terminal and store behind the same two traits.

#### FS-REL-13 A secret is resolved when a program runs, and only into its environment

A secret is resolved only when a recipe step that names it in its environment runs ([FS-PACK-27](10-packs.md)), or when a model provider needs its credential ([FS-MODEL-09](11-models.md)), and the value goes only there. On resolution the value is registered as a known secret for the rest of the process: every output the engine keeps or sends (tool output, run log entries, events, results, messages, prompts) has it replaced by `****`, and a prompt that would hold it is never sent ([FS-MODEL-34](11-models.md)).

- **Source:** decision 0141 (revealed values registered with the redactor); principle FS-PRIN-16; [FS-PACK-27](10-packs.md).
- **Acceptance:**
  - `fs_rel_13_secret_never_leaves_the_environment`: *Given* E10's Android keystore password as `env:LEND_STORE_PASSWORD` with a known value, and a recorded `check` whose output echoes it, *when* G5's local layer runs, *then* the value is in the recipe's environment only, the kept output, the run log and every event show `****` or `<secret>`, and no file under the project holds it.

#### FS-REL-14 What never enters the repository

No file of the project (human files, committed records, generated code, machine files) ever holds: a secret's value; a private key or its armour; a value of `machine` or `person` scope (simulators, devices, SDK and tool paths, signing identities of a machine, keystore paths, account IDs of a person); a trusted root; a notify command; a provider's connection values or credentials; the settings folder's path. Every write of a committed record passes the redactor first, and a write whose content holds a known secret value or key armour is refused and writes nothing (`secret/in-record`, exit 5). The engine writes the people's machine and person values only to the settings folder.

- **Source:** principle FS-PRIN-16; old docs `docs/sherpa.md` §1.6; decision 0141; new: the refusal at write.
- **Acceptance:**
  - `fs_rel_14_record_with_a_secret_is_refused`: *Given* a resolved secret's value registered in the process, *when* a flow answer containing that value is given, *then* it exits 5 with `secret/in-record` and the flow record is unchanged.
  - `fs_rel_14_repository_holds_no_machine_value`: *Given* the committed Lend after E01 to E11, *when* every file under the project is searched for the test machine's simulator name, keystore path, settings folder path, trusted root and secret values, *then* none is found.

### Acts and signatures

#### FS-REL-15 The signing mode

`.sherpa/config.yaml` may set `signing: none | ssh`; when it says nothing the mode is `none`. `.sherpa/settings.yaml` holds the mode only when a command set it (`approvers.simulate`, FS-REL-22), and a mode in both files is `settings/duplicate`. The mode applies to every act of the project: answers, confirmations, readies, accepts, amendments, decisions, the green light, release record versions, the release approval, the approvers chain's own versions and the G0 baseline ([12-eval.md](12-eval.md)). `rpc.hello` reports the mode ([14-protocol.md](14-protocol.md)).

- **Source:** decision 0179 (signing optional, `none` default); principle FS-PRIN-11; owner (2026-12-16: signing per project, real keys a final follow-up).
- **Acceptance:**
  - `fs_rel_15_unsigned_by_default`: *Given* Lend with no `signing` key and a git identity, *when* E01 runs to `done`, *then* every act record names that identity and no signature, and no key was read.

#### FS-REL-16 An act record without signing

With `none`, an act record holds: the act's kind, what it is about (flow, question, packet, release record, artifact), the packet's or record's hash, the person as given by git (`git var GIT_AUTHOR_IDENT`: the name, and `name <email>` as the author) and the time. With no git identity the act is refused (`act/no-author`, exit 5); nobody is guessed. A key given with the act is not read.

- **Source:** decision 0179; principle FS-PRIN-11.
- **Acceptance:**
  - `fs_rel_16_no_git_identity_is_refused`: *Given* Lend with no git identity configured, *when* a flow answer is given, *then* it exits 5 with `act/no-author` and nothing is written.

#### FS-REL-17 A signed act

With `ssh`, every act is signed on the engine's machine with the person's SSH key: the key named by the act's `key` parameter, a path to a private key or to the public half of a key held by the SSH agent; else the key path in the person's settings (`signing.key`); never a key found by default (`signing/no-key`, exit 5, naming the setting). The engine signs the RFC 8785 canonical JSON of the act's data (FS-REL-16's fields, without the signature) by running `ssh-keygen -Y sign` with the act's namespace (FS-REL-18); the act record adds the signature, the signer's public key fingerprint and where the key came from (`given` or `settings`). A `key` parameter that holds key material rather than a path is refused before anything runs (`secret/value`, exit 2). An act from a connection that is not on the engine's machine is refused ([14-protocol.md](14-protocol.md)), in both modes.

- **Source:** decisions 0179 (`keySource`, never the default key), 0207 (signing stays with `ssh-keygen`; the key never leaves the machine); old docs `docs/sherpa.md` §2.8, §9.8; plan §1.3.
- **Acceptance:**
  - `fs_rel_17_default_key_is_never_taken`: *Given* a copy with `signing: ssh`, a key at `~/.ssh/id_ed25519` and none given or set, *when* a green light is given, *then* it exits 5 with `signing/no-key` naming `signing.key`.
  - `fs_rel_17_signed_act_names_its_key_source`: *Given* E11's copy with a throwaway key given by path, *when* an answer is given, *then* its record holds a signature under the answer's namespace, the key's fingerprint and `keySource: given`.

#### FS-REL-18 One namespace per kind of act

Signatures use fixed namespaces: `sherpa-answer` (answers, confirmations, readies, accepts, amendments, intents, decisions, proposal groups), `sherpa-approval` (green lights and release approvals), `sherpa-release` (release record versions), `sherpa-approvers` (approvers chain versions) and `sherpa-baseline` (the G0 baseline). A signature made under another namespace than its act's does not verify.

- **Source:** old docs `docs/sherpa.md` §2.8 (namespaces approval, approvers, release, baseline, answer); decision 0142 (`sherpa-release`); new: one list, no ratification.
- **Acceptance:**
  - `fs_rel_18_wrong_namespace_does_not_verify`: *Given* E11's copy and a green-light record whose signature was made under `sherpa-answer`, *when* the approval is read, *then* it is `signing/invalid` and the flow's apply refuses it.

#### FS-REL-19 Signatures are verified in process

Every reader of a signed act (the flow driver, readiness, a gate, the apply, the release record's checks) verifies it in process, with no tool run: the namespace is the act's, the signed data is the canonical JSON of the record's fields, and the signer's key is in the approvers chain version that was the head when the act was given. An act whose signature does not verify is `signing/invalid` and counts as never given: what it would have allowed waits as if it were absent. With `none`, no signature is read and every act record counts.

- **Source:** decision 0207 (signatures of `ssh-keygen -Y sign` verified in process, namespace and data checked); old docs `docs/sherpa.md` §2.8.
- **Acceptance:**
  - `fs_rel_19_tampered_act_counts_as_absent`: *Given* E11's copy after its green light, with the approval record's packet hash changed on disk, *when* the apply runs, *then* it reports `signing/invalid` and applies nothing, and the flow waits for a green light.

> **Note 2026-12-18 (M10): signed flow acts.** Every act method of a flow (`flow.*` acts and `finding.decide`) runs with the project's signer: in a project that signs, it first checks the key (the act's `key`, else `signing.key`) and the trusted chain, refusing before anything is written; after the engine recorded the act, in the same call and under the writer lock, it seals what the act gave. A seal is an act of kind `answer` (namespace `sherpa-answer`) whose `about` is `<flow>#<kind>:<key>` and whose `hash` is the hash of the canonical JSON of what the person gave: an answer to a flow question (`answer:<question>`, text, rung, author, time), an intent (`intent:<round>`, text, neutral, author, time; what the machine adds later is not the person's), a confirmation (`confirmation:<packet>`), a decision on the flow (`decided:<n>`) and a decision on a finding given for the flow (`decision:<act>`, the choice, reason, element hash and finding key). Seals are kept in the flow record's `acts`, which an unsigned project never writes. The green light's approval record has its act signed in place under `sherpa-approval`. Every reader of a flow record in the engine and the protocol takes it as it counts: an entry with no seal of the same hash that verifies is taken out (an answer unanswered, an intent, confirmation or decision not given), so the flow waits for it again, and an attempt whose approval does not verify, or whose act names another packet, has no green light: the flow waits for one, the apply refuses with `signing/invalid`, and a new green light writes the approval record anew. Within the act's own call what it gave counts until its seal is written; the next write of the record drops an entry that does not count. The act's person is the one its call names (the host's git identity). `ssh-keygen` runs on the engine's machine, never through a tool recording.

> **Note 2026-12-18 (M10): link turns, decisions as the gates read them, and the local programs.** (1) *Link turns.* Every person's turn of a link a flow opened (request, answer, review, ready, propose, accept, change, amendment; `by: developer`) is sealed like the flow's own entries, in the flow record's `acts`, as `<flow>#turn:<link>/<n>` on the hash of the whole turn as written (purpose `link-turn/1`); the link names its flow, so every turn has one. A link is append-only, so a person's turn that does not count cannot be given again: every read of the flow's interview and every act on it is refused with `signing/invalid` naming the turn (exit 5) and writes nothing, until the people restore the link. Within the act's own call what it wrote counts until sealed, as for the flow's entries, and the status an act answers with is read the same way. (2) *Decisions as the gates read them.* Every read of a findings record by the engine (`gate.run`, the flows, `finding.decide`) takes it as it counts: in a project that signs, a decision given by `finding.decide` (an answer with no turn on a finding asked of a flow) is read only when that flow's record holds its seal (`<flow>#decision:<act>`) of the same hash and the seal verifies against the project's approvers chain; otherwise it is left out and the finding stands as before it (asked, else open), so it is asked again. Whether the chain is trusted is checked at every act, before anything is written. An answer given in a link turn counts with its turn (1). Decisions taken before the project began to sign count as absent, like every other act. (3) *The local programs.* `git` (the act's author) and `ssh-keygen` (keys and signatures) are local programs an act runs on the engine's machine, never tool calls: they reach no network and read no machine setting, so a tool recording (`SHERPA_TOOLS`) neither answers nor records them, like `git` in FS-FLOW-60. The release context names them apart from the recipes' tools. `brief.answer`'s decision, which has no flow, is sealed in the brief's decision log (05 FS-BRIEF-44's reading of this date).

#### FS-REL-20 The approvers chain

A project that signs keeps `.sherpa/approvers/0001.yaml`, `0002.yaml`, …: each version holds its number, the SHA-256 of the previous version's bytes (none for the first), `people: [{id, name, key}]` (the public key line), and the signature of one person of the chain. Version 1 is signed by a person it lists; version N by a person listed in version N−1. `approvers.sign {add?, remove?, key?}` writes the next version. Every read checks the chain: file names in order, each `previous`, each signature (`approvers/chain`). With `ssh`, a chain with any problem, or none, means no act can be given (`approvers/chain`, exit 5) and no signed act counts. People have no roles: any listed person may sign any act ([FS-PRIN-10](00-principles.md)). `approvers.list` is a read.

- **Source:** old docs `docs/sherpa.md` §2.8 (approvers file, chain); decisions 0046, 0178 (no roles; old `roles` ignored), 0179.
- **Acceptance:**
  - `fs_rel_20_unlisted_signer_is_refused`: *Given* E11's copy whose chain lists the throwaway key only, *when* an act is signed with another key, *then* it exits 5 with `signing/invalid` naming the key's fingerprint as unknown.
  - `fs_rel_20_broken_chain_stops_every_act`: *Given* the same copy with `0002.yaml`'s `previous` edited, *when* any act is given, *then* it exits 5 with `approvers/chain`.

#### FS-REL-21 The trusted root lives with the person

A chain counts only when the SHA-256 of its version 1 is among the person's trusted roots: `trustedRoots` in the settings folder's `settings.yaml`, or `SHERPA_TRUSTED_ROOTS` (comma-separated). `approvers.trust {root}` adds a root there after the person was shown the chain's first version and its signer. A root is never read from the project, so an edit of the repository cannot change who is trusted. An untrusted chain is `approvers/untrusted` (exit 5 for an act, a failed condition for a reader).

- **Source:** old docs `docs/sherpa.md` §2.8 (trust root in the person's settings, never in the repository); principle FS-PRIN-16.
- **Acceptance:**
  - `fs_rel_21_untrusted_chain_refuses_acts`: *Given* E11's copy and a settings folder with no trusted root, *when* an act is given, *then* it exits 5 with `approvers/untrusted`.

#### FS-REL-22 `approvers.simulate` works only on a copy

`approvers.simulate` sets `signing: ssh` in the project's `.sherpa/settings.yaml`, makes a throwaway SSH key pair in the settings folder, writes approvers version 1 listing one person named `simulated-owner` with that key and signed by it, and adds its root to the settings folder's trusted roots. It is refused unless `$SHERPA_HOME` names the settings folder explicitly (`approvers/simulate-home`, exit 5), and refused on a project that already has an approvers chain or sets `signing` in its configuration (`approvers/simulate-real`, exit 5). Every act signed this way names `simulated-owner`, so a review sees it. It is for tests and for work on copies; real keys are a final follow-up of the rewrite.

- **Source:** old docs `docs/sherpa.md` §2.8 (simulation on a copy); decision 0179 (`approvers simulate` sets `ssh`); owner (signatures deferred; `approvers simulate` on copies); new: the two guards.
- **Acceptance:**
  - `fs_rel_22_simulate_on_a_copy`: *Given* a copy of Lend after E01 and `$SHERPA_HOME` set to a temporary folder, *when* `approvers.simulate` runs, *then* `.sherpa/settings.yaml` says `ssh`, `0001.yaml` lists `simulated-owner`, the root is trusted in that folder only, and E04 then runs to `done` with every act signed.
  - `fs_rel_22_simulate_without_home_is_refused`: *Given* the same copy with `$SHERPA_HOME` unset, *when* `approvers.simulate` runs, *then* it exits 5 with `approvers/simulate-home` and nothing is written.

### The release record

#### FS-REL-23 The release record of a composition

`.sherpa/release/<composition>/<nnnn>.yaml`, numbered from `0001`, is a chain per frozen composition. Each version holds the whole state: its number; the SHA-256 of the previous version's bytes (none for the first); the composition; `release: {version, build?, surface?}`; `targets.<target>.<field>`, the identity values (by environment when the field is `perEnvironment`); and the act that wrote it (FS-REL-16, FS-REL-17). The **head** is the last version when every check of FS-REL-24 passes on the chain.

- **Source:** decision 0142 (the release record, whole state per version); old docs `docs/sherpa.md` §8.3.
- **Acceptance:**
  - `fs_rel_23_each_version_holds_the_whole_state`: *Given* E10 after a link and two cuts, *when* the record's three versions are read, *then* each holds every identity field and the release, and each `previous` is the SHA-256 of the version before.

#### FS-REL-24 The chain is checked on every read, and a broken chain has no head

Every read of a release record checks: file names in order with no gap (`release/chain`); each `previous` (`release/chain`); each version's shape (`release/shape`); each act, and with `ssh` each signature against the approvers chain (`release/signer`); that version and build only grow (`release/monotonic`); each identity field is declared by its target's pack, matches its type and pattern, and has a value per environment when it must (`release/field`, `settings/unknown`). A chain with any problem has no head: nothing in it counts, no command may add to it until it is repaired, and every reader reports the problem.

- **Source:** decision 0142 (the checks, no head); old docs `docs/sherpa.md` §5.7 (layer `record`).
- **Acceptance:**
  - `fs_rel_24_edited_version_breaks_the_chain`: *Given* E10's record with version 2 edited after version 3 was written, *when* `release.show` runs, *then* it reports `release/chain`, has no head, and `release.cut` is refused with exit 5.

#### FS-REL-25 Who writes the release record

Only `target.link` and `target.unlink` of identity fields with `app`, and `release.cut`, write the release record, each as one new version and as an act of the person (signed with `ssh`). No flow writes it ([08-flows.md](08-flows.md)), no gate writes it, and no other command does. Any person may write it ([FS-PRIN-10](00-principles.md)); git review judges who did.

- **Source:** decisions 0142 (link and cut write the next version), 0170 (a flow never writes the release record), 0178 (no roles).
- **Acceptance:**
  - `fs_rel_25_flows_never_write_the_release_record`: *Given* E10's record, *when* E04 runs to `done`, *then* `.sherpa/release/` is unchanged.

#### FS-REL-26 Version and build

`release.cut {app, version?}` writes the next version with the release version given and the build number one above the head's (starting at 1). A version lower than the head's is `release/monotonic` (exit 5). For a composition delivered as an app on any target, the version is the person's choice: without `version`, the command shows the head and cuts nothing (exit 3). For a composition delivered as a library on any target, the least version allowed is FS-REL-33's; without `version` the command shows it and cuts nothing (exit 3); a version below it is `release/semver` (exit 5). A build number above the smallest `release.buildMax` the packs of the composition's targets declare is `release/build-max` (exit 5). A library delivered on no target as an app has no build number.

- **Source:** decision 0142 (version and build only grow), 0153 (the least version of a library; positional version; no version shows the proposal), old docs `docs/sherpa.md` §8.3 (build at most 2.1e9, Android's maximum); principle FS-PRIN-17 (the maximum is a pack's); Q-REL-2 ([10-packs.md](10-packs.md) FS-PACK-01 `release.buildMax`).
- **Acceptance:**
  - `fs_rel_26_cut_increments_the_build`: *Given* E10's record with head build 1, *when* `release.cut lend.app 1.0.1` runs, *then* version 3 holds 1.0.1 and build 2.
  - `fs_rel_26_cut_without_version_cuts_nothing`: *Given* the same record, *when* `release.cut lend.app` runs, *then* it exits 3 showing the head and no file is written.
  - `fs_rel_26_build_above_the_packs_max_is_refused`: *Given* a record whose head build equals the smaller `release.buildMax` of Lend's two packs, *when* `release.cut lend.app 1.0.1` runs, *then* it exits 5 with `release/build-max` and no file is written.

#### FS-REL-27 Release units carry the head, outside the code hash

The units a pack marks `release` ([FS-PACK-14](10-packs.md)) carry the head's version, build and identity into the generated bytes; no other unit sees the release record, and release units are left out of the code hash ([FS-GEN-15](09-generation.md)), so a cut or an identity change makes no other unit stale and reopens no G3 verdict. Without a release record, the release units carry a placeholder identity (`local.sherpa.<composition id>`, with `.debug` added for the debug environment, version 0.0.0, build 0): the app builds and runs for a person in `debug`, and G5 never passes on it (`release/unlinked`).

- **Source:** decision 0142 (only release units see the record; placeholder identity); decision 0145.
- **Acceptance:**
  - `fs_rel_27_cut_touches_only_release_units`: *Given* E10 after its first cut, *when* `generate` runs on both targets, *then* only release units changed and every G3 verdict still names the same code hashes.
  - `fs_rel_27_placeholder_builds_debug`: *Given* Lend after E01 with no release record, *when* `run ios` launches the app, *then* its bundle identifier is `local.sherpa.lend.app.debug`.

#### FS-REL-28 `release.show`

`release.show {app?}` is a read that gives, per composition: the head (version, build, identity by target, the act that wrote it), the history, every problem of FS-REL-24, the delivery form per target (FS-REL-30), and the warnings of FS-REL-44 at the engine's clock. It changes nothing and runs no tool.

- **Source:** old docs `docs/sherpa.md` §8.3 (`release show`: head, history, problems).
- **Acceptance:**
  - `fs_rel_28_show_lists_head_and_history`: *Given* E10 after its first cut, *when* `release.show lend.app` runs, *then* it lists two versions, the head's identity for both targets, and writes nothing.

### Delivery

#### FS-REL-29 The brief or the configuration decides each target's delivery form

A frozen composition is delivered on each of its targets as an `app` or a `library`. The form comes from, in order: `delivery.<target>` in `.sherpa/config.yaml`; the brief's architecture entry of topic `delivery` for that target ([05-interview-brief.md](05-interview-brief.md)). When neither says, the form is unsettled (`delivery/unsettled`): generation of the composition on that target and G4 wait for a person (exit 3), naming the brief entry an interview or a flow should settle. The engine never takes `app` by default. A composition may be delivered differently on each target.

- **Source:** decision 0150 (config, then brief; the delivery is intent, approved at the brief); CR-1 §3 (CR-1.4: `delivery` is an architecture topic); principle FS-PRIN-07; new: no default.
- **Acceptance:**
  - `fs_rel_29_brief_decides_the_form`: *Given* Lend's brief with an architecture entry delivering an app on both targets and no `delivery` in the configuration, *when* the delivery of `lend.app` is read, *then* both targets are `app` with source the brief entry.
  - `fs_rel_29_unsettled_delivery_waits`: *Given* a brief with no delivery entry and no configuration key, *when* `generate` runs on iOS, *then* it exits 3 with `delivery/unsettled` for `lend.app` and applies nothing.

#### FS-REL-30 Mismatch and unsupported forms, and `delivery.show`

When the configuration and the brief name different forms for a target, `delivery/mismatch` is an error: `check` reports it, generation refuses that target (exit 5), and G4 fails on it. A form the target's pack does not offer ([FS-PACK-40](10-packs.md)) is `delivery/unsupported` the same way. `delivery.show {app?}` is a read that gives, per composition and target, `{form, source, offered, brief?, config?}`.

- **Source:** decision 0150 (`delivery/mismatch`, `delivery/unsupported`, `delivery show`).
- **Acceptance:**
  - `fs_rel_30_mismatch_refuses_generation`: *Given* Lend's brief delivering an app on Android and `delivery.android: library` in the configuration, *when* `generate` runs on Android, *then* it exits 5 with `delivery/mismatch` and the Android tree is unchanged.

#### FS-REL-31 A library delivery is made of the pack's library block

On a target where a composition is delivered as a library, the pack's library block replaces its app block ([FS-PACK-40](10-packs.md)): its units (template and data only), its registry forms (the first is the default; the `form` setting chooses another), its settings (merged with the pack's, seen only by library units), its surface templates, its extra dependencies and its checks. The roles `library.build`, `library.stage`, `library.consumer`, `library.override`, `library.package` and `check` are its recipes ([FS-PACK-29](10-packs.md)); a role the block lacks makes the gate that needs it report its own rule ([07-gates.md](07-gates.md)). The consumer app the engine builds to prove the library is never shipped and never part of the library's product.

- **Source:** decisions 0151, 0152, 0154, 0155, 0156; old docs `docs/sherpa.md` §8.5.
- **Acceptance:**
  - `fs_rel_31_library_units_replace_app_units`: *Given* Lend delivered as a library on Android, *when* the target is planned, *then* every unit of the library block is planned, none of the app block's, and the library's settings are seen only by library units.

#### FS-REL-32 The library surface

The surface of a library is the list of public names the pack's surface templates render for each element of the composition's closure, by kind, with their `when` conditions ([FS-PACK-40](10-packs.md)), sorted by Unicode scalar value. It is written to the generated tree as the `api` data unit ([FS-PACK-17](10-packs.md)). `library.surface {app, target}` is a read that returns it. What G3 and G4 check against it (a public name missing or extra, the consumer build, a port overridden) is [07-gates.md](07-gates.md)'s.

- **Source:** decisions 0151 (the surface, `api.json`), 0152 (the boundary checked after the build); old docs `docs/sherpa.md` §8.5.
- **Acceptance:**
  - `fs_rel_32_surface_names_the_port_contract`: *Given* Lend delivered as a library on iOS, *when* `library.surface lend.app ios` is read, *then* it includes `LoanStoreContract` and is sorted, and the tree is unchanged.

#### FS-REL-33 The least version of a library

For a composition delivered as a library on any target, the least next version is: `0.1.0` for the first release; after that, the highest of the version levels ([FS-IR-70](02-ir.md)) between the IR versions of the composition's closure at the last release and now, and the surface's own difference (a name removed or changed is major, a name added is minor, a file gone from the closure is major). One version covers every target. The release records the surface it published (`release.surface`: the closure's versions and the names). G5's record layer refuses a release below it (`release/semver`) and a release whose recorded surface is not the library's current one (`release/surface`).

- **Source:** decision 0153 (`semverMinimum`, `release/semver`, `release/surface`, one version for both targets).
- **Acceptance:**
  - `fs_rel_33_removed_name_needs_a_major`: *Given* Lend released as a library at 1.2.0 and a later frozen `lend.loan-store` that removes an operation, *when* `release.cut lend.app` runs with no version, *then* it shows 2.0.0 as the least version, citing the removed name.

### G5

#### FS-REL-34 G5 is outside flows

G5 runs on `<composition>@<target>[:<env>]` (environment `release` when none is named) for a frozen composition delivered on that target, with `gate.run {gate: G5, artifact}`, a write that writes only machine files (the artifact and tool work under `.sherpa/cache/`) and the G5 packet. Its layers run in this order: `record`, `g4`, `floors`, `local`, `package`, `online`, `approval` (FS-REL-35 to FS-REL-42). They follow [07-gates.md](07-gates.md) FS-GATE-02 and FS-GATE-03: a layer that fails ends the gate and the later ones are `not-run`; a layer that waits lets the next run; except that a `record` layer that waits ends the gate too, because every later layer reads the record. The gate's status is `pass`, `fail` or `waits`, with 07's exits (0, 1, 3). The release approval act is FS-REL-42. G5 never writes the release record, never uploads anything, and is never run by a flow ([08-flows.md](08-flows.md)).

- **Source:** decision 0147 (G5, the layers, uploading out of scope); decision 0170 (G5 stays outside flows); principle FS-PRIN-08 (the release is the one approval outside flows).
- **Acceptance:**
  - `fs_rel_34_layers_stop_at_the_first_failure`: *Given* Lend with no release record, *when* G5 runs on `lend.app@ios`, *then* the `record` layer `waits` with `release/unlinked`, every later layer is `not-run`, and no tool ran.

#### FS-REL-35 Layer `record`

The `record` layer passes when: the release record has a head (FS-REL-24) with every identity field the target's delivery form needs resolved for the environment (`release/field`); no identity override is in effect (FS-REL-05); the release units on disk are current for the head (`release/units`); for an app, the icon is not a placeholder (`release/icon`); and, for a library, FS-REL-33 holds. With no record at all the layer `waits` (`release/unlinked`). An open question of the app's brief whose `closesAt` is G5 is not a check of this layer: G5 asks it before its first layer as [07-gates.md](07-gates.md) FS-GATE-02 says (`question/overdue:<Q-n>`), and the release packet is not staged while it is open.

- **Source:** decisions 0142, 0147 (layer `record`), 0153; Q-APP-5 (Lend's Q-1 closes at the release).
- **Acceptance:**
  - `fs_rel_35_open_brief_question_holds_the_release`: *Given* E10 with Lend's Q-1 still open, *when* G5 runs on `lend.app@ios`, *then* the gate `waits` with `question/overdue:Q-1`, the `record` layer still runs, and no release packet is staged.

#### FS-REL-36 Layer `g4`

The `g4` layer passes when G4 on the composition passed and is complete for the code now in the project on that target: each IR file of the closure has a G3 verdict for its current code hash, named under a green light ([07-gates.md](07-gates.md), [08-flows.md](08-flows.md)). A code hash without a verdict (code generated outside a flow after a change) fails the layer (`g5/g4`) naming the file.

- **Source:** decision 0147 (layer `g4`); decision 0183 (G3 verdicts under a green light); Q-GEN-1 (verdicts on a moved code hash are void until a flow runs G3).
- **Acceptance:**
  - `fs_rel_36_code_without_verdict_fails`: *Given* E10 with an iOS unit of `lend.loans` regenerated outside a flow to other bytes, *when* G5 runs, *then* the `g4` layer fails with `g5/g4` naming `lend.loans`.

#### FS-REL-37 Layer `floors`

The `floors` layer evaluates the dated rules of the delivery form's block ([FS-PACK-40](10-packs.md)): a floor whose date is past at the engine's clock and that the target does not meet (a platform value below its `atLeast`, or a unit that does not exist) is an error (`floors/<id>`); a floor not met that takes effect within 90 days is a warning. The engine knows no store and no date of its own: every floor is pack data.

- **Source:** decision 0147 (floors: past is an error, within 90 days a warning); principle FS-PRIN-17.
- **Acceptance:**
  - `fs_rel_37_past_floor_fails`: *Given* a fixture pack floor `sdk-x` after 2026-01-01 requiring a platform value the recorded tools report below, and the clock at 2026-12-24, *when* G5 runs, *then* `floors` fails with `floors/sdk-x`; *and* with the clock at 2025-11-01 it passes with a warning.

#### FS-REL-38 Layer `local`

The `local` layer runs each `check` recipe the delivery form lists (`release.checks` for an app, `library.checks` for a library) with the resolved settings, secrets in its environment only. A check passes when its result says `ok`; a check that names an identity field in `equals` passes only when the value it emitted equals that field's resolved value (`local/<check>`). The layer keeps each check's fingerprint and expiry for the packet and for FS-REL-44's warnings.

- **Source:** decision 0147 (layer `local`, `equals`, fingerprints and expiry); old docs `docs/sherpa.md` §8.4; [FS-PACK-35](10-packs.md) (a check's result).
- **Acceptance:**
  - `fs_rel_38_upload_key_must_equal_identity`: *Given* E10's Android `upload-key` check whose recorded result emits a certificate fingerprint other than the head's `uploadCert`, *when* G5 runs on `lend.app@android`, *then* `local` fails with `local/upload-key`.

#### FS-REL-39 Layer `package`

The `package` layer runs the form's package recipe (`app.package` or `library.package`) in the release environment and takes the one artifact it emits, hashing its bytes. When the head, the environment, the checks' fingerprints and the code hashes are those of an earlier G5 artifact still in the cache with the hash it was recorded with, that artifact is reused and no recipe runs. A recipe that fails, or emits no artifact, fails the layer (`g5/package`).

- **Source:** decision 0147 (layer `package`, reused when inputs are equal); [FS-PACK-29](10-packs.md), [FS-PACK-35](10-packs.md).
- **Acceptance:**
  - `fs_rel_39_artifact_is_reused`: *Given* E10 after a G5 run that packaged the iOS app, *when* G5 runs again with nothing changed, *then* the package recipe did not run and the packet names the same artifact hash.

#### FS-REL-40 Layer `online`

The `online` layer runs only with `--online`, or always when the configuration says `release.online: required`. It runs the form's online checks; when the pack declares none, it is a warning, or an error when `required` (`g5/online`). Without `--online` and `required`, it is skipped and the packet says so.

- **Source:** decision 0147 (layer `online`; no pack command yet, advisory).
- **Acceptance:**
  - `fs_rel_40_required_online_without_checks_fails`: *Given* `release.online: required` and packs with no online check, *when* G5 runs, *then* `online` fails with `g5/online`.

#### FS-REL-41 The release packet

When every earlier layer passed, G5 stages its packet ([07-gates.md](07-gates.md) for packets and their language): the delivery form and, for a library, its coordinates, registry form and surface size; the composition, target and environment; the release record's head (version number, hash, who wrote it); the release (version, build); the identity resolved for the environment; what the app asks for and the data uses, as a store will show them (from the app facts, [FS-PACK-39](10-packs.md)); the checks' fingerprints and the earliest expiry; the artifact's path and hash; and the warnings of earlier layers. The packet is kept by hash under `.sherpa/release/<composition>/packets/`, and the layer `approval` `waits` until a release approval for it exists.

- **Source:** decisions 0147 (the packet's content), 0155 (the library's packet).
- **Acceptance:**
  - `fs_rel_41_packet_names_identity_and_artifact`: *Given* E10 with every earlier layer passing on `lend.app@ios`, *when* G5 runs, *then* the packet names the head, the team, the release app ID, the contacts and notifications usages, the signing fingerprint and the artifact's hash, and the gate `waits`.

#### FS-REL-42 The release approval

`gate.approve {gate: G5, artifact, packet}` is the one approval outside flows ([FS-PRIN-08](00-principles.md)). It checks the packet as [FS-PRIN-09](00-principles.md) says and writes one approval record `.sherpa/approvals/RL-<uuid>.yaml`: the composition, target and environment, the packet's hash, the release record head's hash, the fingerprints, the artifact's hash, and the act (FS-REL-16, FS-REL-17), signed under `sherpa-approval` when the project signs (FS-REL-18) and verified by every later G5 run as FS-REL-19 says; an approval whose signature does not verify counts as absent. An approval counts only while each of those is unchanged: a new head, another environment, a changed fingerprint or another artifact makes the next G5 run wait again. Any person may give it. `gate.approve` for any other gate is refused (`gate/flow-only`, [08-flows.md](08-flows.md)).

- **Source:** decisions 0147 (the approval bound to head, environment, fingerprints and artifact), 0183 (`gate.approve` remains for G5 only), 0178 (no roles); principle FS-PRIN-08.
- **Acceptance:**
  - `fs_rel_42_approval_passes_g5`: *Given* E10 at the G5 packet of `lend.app@ios`, *when* the release approval is given on its hash, *then* one `RL-` record exists and the next G5 run passes with zero tool runs beyond the checks.
  - `fs_rel_42_new_head_voids_the_approval`: *Given* the same approval, *when* `release.cut lend.app 1.0.1` runs and G5 runs again, *then* the gate `waits` with a new packet.

#### FS-REL-43 `target.check`

`target.check {target?, app?, env?, online?}` runs, for each target asked, the `record`, `floors` and `local` layers of G5 and the resolution of every setting, and reports each problem with how to fix it. It writes only machine files (tool work under `.sherpa/cache/`) and no committed record. It exits 0 when every layer passes, 3 when a value or a question waits for a person, 1 when a check fails.

- **Source:** decision 0147 (`target check` runs record, floors and local, and changes nothing); old docs `docs/sherpa.md` §8.1.
- **Acceptance:**
  - `fs_rel_43_check_writes_no_record`: *Given* E10 before its first G5, *when* `target.check --app lend.app` runs for both targets, *then* no committed record changed and the exit is 3 naming Q-1.

#### FS-REL-44 Expiry warnings

At the engine's clock, a floor that takes effect within 90 days and a signing material (a check's `expires`) that expires within 30 days are warnings in `target.check`, `release.show` and G5's packet, and are what the server's `release` event reports ([14-protocol.md](14-protocol.md)). An expired signing material fails its `local` check. A warning never stops anything.

- **Source:** old docs `docs/sherpa.md` §8.4 (the periodic check warns at 90 days for a floor and 30 for signing material).
- **Acceptance:**
  - `fs_rel_44_certificate_expiring_soon_warns`: *Given* E10's iOS signing check emitting an expiry 20 days after the engine's clock, *when* `release.show lend.app` runs, *then* it lists a warning for that fingerprint and G5 still passes its `local` layer.

### Launch

#### FS-REL-45 `run` launches the app for a person to look at

`run {target, app?}` builds the composition's debug app in the generated tree's work folder and runs the pack's `app.launch` recipe ([FS-PACK-29](10-packs.md)) with the resolved machine settings (a simulator, an emulator, a device). It is never a gate and decides nothing; it writes only machine files (build products under `.sherpa/cache/build/<target>/`); it works with the placeholder identity (FS-REL-27); a missing machine value waits for a person (FS-REL-10); a target whose delivery form is a library is refused (`run/library`, exit 5).

- **Source:** [FS-PACK-29](10-packs.md) (`app.launch`, called by `run`, never a gate); plan §3.9 (recipes: launch); decision 0145.
- **Acceptance:**
  - `fs_rel_45_launch_runs_the_recipe`: *Given* Lend after E01, a simulator in the machine file and a tool recording of the build and the launch, *when* `run ios` runs, *then* the recipe's boot, install and start steps ran with that simulator, and no committed file changed.

### End to end on Lend

#### FS-REL-46 Release of Lend (E10) and signed acts on a copy (E11)

E10 runs on Lend after E01: `target.link` of the iOS team and app IDs and the Android app ID and upload certificate with `app: lend.app`; machine values for the simulator, emulator and keystore path; `target.secret` of the keystore password as an `env:` reference; Q-1 answered; `release.cut lend.app 1.0.0`; G5 on both targets through every layer to the packet; one release approval per target; G5 passing. Then the same composition delivered as a library on Android, cut at the least version FS-REL-33 gives, through G5. E11 runs `approvers.simulate` on a copy, then E04 with every act signed and verified, and checks that a forged signature counts as absent.

> **Note 2026-12-18 (M9, Q-APP-9 of [16-reference-app.md](16-reference-app.md)):** "the same composition delivered as a library on Android" is read as Q-APP-9 decides: in the same project, after 1.0.0, a brief flow amends the brief's `delivery` entry for Android (FS-APP-58's words), which regenerates the Android tree from the library block; the two versions then sit in one release record without `delivery/mismatch` (FS-REL-30).

- **Source:** plan §4.4 (E10, E11); [16-reference-app.md](16-reference-app.md).
- **Acceptance:**
  - `fs_rel_46_e10_release_end_to_end`: *Given* Lend after E01, the tool recordings of the checks and packages, and the secret's value in the test's environment only, *when* E10 runs, *then* `.sherpa/release/lend.app/` holds two versions, `.sherpa/approvals/` holds one `RL-` record per target, both G5 runs pass, and no file under the project holds the secret's value.
  - `fs_rel_46_e11_signed_acts_on_a_copy`: *Given* a copy of Lend after E01 and a temporary `$SHERPA_HOME`, *when* E11 runs, *then* every act of E04 is signed under its namespace by `simulated-owner`, each verifies, and one forged answer counts as absent.

## Deliberate differences

- **Acts on the release are any person's.** The release record, its identity changes and the G5 approval were an owner's (0140 q3, `rolesFor("G5")`); now any person may give them. Reason: no roles (P-C, 0178, FS-PRIN-10).
- **The release record and the approvers chain follow the project's signing mode.** They were signed chains in both modes (0179). With `none` a version is an act record of the git identity; the `previous` hashes still bind the chain. Reason: FS-PRIN-11 has no exception; real keys are a final follow-up. See Q-REL-1.
- **No default delivery form.** `app` was the default when neither the configuration nor the brief said; now the form is unsettled and waits (`delivery/unsettled`). Reason: FS-PRIN-07; under CR-1 `delivery` is an architecture topic the interview always covers.
- **The build number's maximum comes from the packs** (`release.buildMax`, the smallest of the composition's targets), instead of the engine's 2.1e9. Reason: FS-PRIN-17 (that number is Android's). See Q-REL-2.
- **Project values set by a command go to `.sherpa/settings.yaml`;** `target link --per-project` no longer rewrites `config.yaml`. Reason: plan Q7, FS-REC-04.
- **Machine values for one project are keyed by the main working tree,** so worktrees share them. Reason: worktree flows run in another folder ([08-flows.md](08-flows.md)).
- **A committed record holding a known secret value is refused at write** (`secret/in-record`). Reason: FS-PRIN-16 made testable at the write, not only at the output.
- **Signatures are verified in process,** with no `ssh-keygen -Y verify` run; signing still runs `ssh-keygen`. Reason: decision 0207.
- **No ratification** (`.sherpa/ratified.yaml`, `approvals ratify`). Reason: no unsigned old records exist (OD-30, 0206).
- **`approvers.simulate` has two guards:** an explicit `$SHERPA_HOME` and no existing chain or configured mode. Reason: it was documented "never on a real project" but not enforced. See Q-REL-3.
- **One list of signature namespaces,** prefixed `sherpa-`, with every in-flow act under `sherpa-answer` and both approvals under `sherpa-approval`. Reason: the old list mixed act kinds (`approval`, `answer`, `ratification`).
- **A brief question due at the release holds G5** (asked by the gate as `question/overdue`, FS-GATE-02, no release packet while open). Reason: Q-APP-5 (Lend's Q-1 closes at the release).
- **`target.check` is a write of machine files only,** not a read, because its checks run programs that write their work folder. Reason: FS-PRIN-13 (reads change no byte under the project).
- **The config's deprecated `adapters` block is gone.** Reason: no old configuration exists (0206).

## Decided questions

The owner accepted every recommendation below on 2026-12-17 (SP-C review); each is now part of the rules above.

- **Q-REL-1 Signing the release.** Should the release record, its identity changes and the release approval follow the project's signing mode (FS-REL-15, FS-REL-25, FS-REL-42), or always need an SSH signature, as the old chains did? **Recommendation:** follow the mode: FS-PRIN-11 has no exception and `none` still binds every version by hash and records who acted; a project that publishes to a store should set `ssh`, and G5's packet says which mode the record was written under. Blocks FS-REL-15, FS-REL-23, FS-REL-25, FS-REL-42. **Decided (2026-12-17):** as recommended.
- **Q-REL-2 The build number's maximum.** A pack field (`release.buildMax`, the smallest among the composition's targets), or a constant of the engine (2,100,000,000)? **Recommendation:** a pack field: the limit is the Android store's, and the engine names no platform. This adds one key to the packs' manifest ([10-packs.md](10-packs.md)). Blocks FS-REL-26. **Decided (2026-12-17):** as recommended. Applied to [10-packs.md](10-packs.md) FS-PACK-01.
- **Q-REL-3 Guarding `approvers.simulate`.** Refuse it unless `$SHERPA_HOME` is set explicitly and the project has no chain and no configured `signing`? **Recommendation:** yes (FS-REL-22): the throwaway key and its trusted root then never reach a person's real settings folder, and a real project cannot be turned into a simulated one by accident. Blocks FS-REL-22. **Decided (2026-12-17):** as recommended.
- **Q-REL-4 Credential stores beyond the macOS keychain.** `keychain:` reads the operating system's credential store through its command-line tool; Linux's secret service was recognised and refused before. Keep refusing other stores? **Recommendation:** yes, `secret/reference`, until a person needs one; `env:` and `file:` work everywhere, and CI uses `env:`. Blocks FS-REL-11. **Decided (2026-12-17):** as recommended.
- **Q-REL-5 Unsettled delivery.** Wait for a person when neither the configuration nor the brief settles a target's form (FS-REL-29), or keep `app` as the default? **Recommendation:** wait: the form decides what is built and published, so it is the person's, and under CR-1 the architecture interview or proposals always ask it. Blocks FS-REL-29. **Decided (2026-12-17):** as recommended.
