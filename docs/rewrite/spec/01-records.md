# 01 Records (`REC`)

## Purpose

This file is the map of a project on disk: every file and folder the engine reads or writes, who writes it, whether git keeps it, and which file of this specification details its content. It then states the rules every record obeys: how records are written and read, how they are identified and hashed, how writes stay whole across crashes and processes, and how machine files are cleaned up. The content of each record type is specified in its own area file.

## Concepts

- **Project:** a folder with `.sherpa/` in it ([README.md](README.md) §Words). Paths below are relative to the project's root.
- **Record:** a file the engine writes under the project to remember something.
- **Committed record:** a record meant to be reviewed in git (P-C). A clean clone has it.
- **Machine file:** a file of one machine only (caches, run logs, the lock, staging, a write in progress). Git ignores it; deleting it never changes a result, only speed.
- **Human file:** a file people write and the engine only reads.
- **Canonical form:** the one byte form the engine writes for a given value (FS-REC-05, FS-REC-08, FS-REC-09).
- **Record ID:** the identifier of a record born from an event (a flow, a decision, a question, a finding, an act), unique across branches and machines (FS-REC-10).
- **Value hash:** the hash of a typed value under a purpose tag (FS-REC-13).
- **Writer lock:** the lock that makes one write at a time (FS-REC-16).
- **Apply:** bringing a set of files computed in a staging copy into the project in one journaled step (FS-REC-17).
- **Settings folder:** the person's folder outside every project, `~/.config/sherpa/` or `$SHERPA_HOME` ([13-targets-release.md](13-targets-release.md)).

## The map

**Classes.** `C` committed record (engine writes, git keeps), `M` machine file (engine writes, git ignores), `H` human file (people write, engine reads). "Detail" names the file that specifies the content.

### Project root

| Path | Holds | Class | Detail |
|---|---|---|---|
| `.sherpa/` | the engine's folder; its presence makes a folder a project | — | this file |
| `generated/<target>/` | the complete native project of one target, as generated | C | [09-generation.md](09-generation.md) |
| `.sherpa/locks/<target>.json` | the generation lock: every generated file with the hashes of its inputs and content | C | [09-generation.md](09-generation.md) |
| `native/<target>/` | code people own (port modules, hook bodies), built with the generated project | H | [09-generation.md](09-generation.md), [10-packs.md](10-packs.md) |
| the path of a strings catalogue (an asset of format `strings`, such as `strings/loans.csv`) | the texts of an app's string keys, one column per project language; the engine adds the rows of new keys and changes an existing row only through a step of a flow (SP-C, 2026-12-17: Q-WRITE-2) | C | [02-ir.md](02-ir.md) FS-IR-49, [06-ir-writing.md](06-ir-writing.md) FS-WRITE-19 |

### `.sherpa/`: human files

| Path | Holds | Class | Detail |
|---|---|---|---|
| `config.yaml` | the project's configuration (targets, tiers and models, prices, signing mode, repair bounds, risk classes, delivery) | H | [11-models.md](11-models.md), [13-targets-release.md](13-targets-release.md) |
| `rules/<name>.yaml` | team rules (`TR-n`) | H | [06-ir-writing.md](06-ir-writing.md), [07-gates.md](07-gates.md) |
| `profiles/<id>/` | the project's own IR profiles | H | [02-ir.md](02-ir.md) |
| `packs/<target>/` | the project's installed copy of a pack, written once by `pack install` (Q-PACK-2) | H | [10-packs.md](10-packs.md) |

### `.sherpa/`: committed records

| Path | Holds | Detail |
|---|---|---|
| `.gitignore` | exactly the machine paths of this map (FS-REC-02) | this file |
| `settings.yaml` | values the engine sets for the project (project-scope target settings, the signing mode set by a command) | [13-targets-release.md](13-targets-release.md) |
| `briefs/<brief>.brief.yaml` | the brief | [05-interview-brief.md](05-interview-brief.md) |
| `briefs/<brief>.<n>.<kind>.yaml` | the links of the brief's chain (`functional`, `architecture`, `clarify`, `amendment`), append-only transcripts | [05-interview-brief.md](05-interview-brief.md) |
| `sources/` | snapshots of the documentation IR files cite, named by hash (SP-C, 2026-12-17: Q-BRIEF-6) | [06-ir-writing.md](06-ir-writing.md) FS-WRITE-20 |
| `decisions/<log>.yaml` | a decision log (`D-…`), append-only | [05-interview-brief.md](05-interview-brief.md), [06-ir-writing.md](06-ir-writing.md) |
| `conventions.yaml` | conventions born from answers | [05-interview-brief.md](05-interview-brief.md) |
| `ir/<id>.yaml` | IR files, draft or current frozen version, named by the file's `id` | [02-ir.md](02-ir.md) |
| `ir/frozen/<id>/<version>.yaml` | the immutable copy of each frozen version | [02-ir.md](02-ir.md) |
| `ir/operations/<id>.jsonl` | the recorded operations of each IR file | [06-ir-writing.md](06-ir-writing.md) |
| `tests/<id>/<version>/` | stored oracles (vectors, walks) and scenarios of a frozen version | [04-semantics.md](04-semantics.md) |
| `mutants/<id>.yaml` | mutants declared equivalent | [04-semantics.md](04-semantics.md) |
| `views/<id>.md` | the Markdown view of each IR file | [15-diagrams.md](15-diagrams.md) |
| `views/layout.yaml` | positions a person moved in a diagram, written through an act (plan Q13) | [15-diagrams.md](15-diagrams.md) |
| `questions/<ir>.yaml` | the reviser's questions on an IR file | [06-ir-writing.md](06-ir-writing.md) |
| `findings/<gate>-<subject>.yaml` | the findings of a gate on a subject | [07-gates.md](07-gates.md) |
| `verdicts/<gate>-<subject>-<hash12>.yaml` | verdict records: program verdicts and sampled judge verdicts, keyed by the subject's hash | [07-gates.md](07-gates.md) |
| `policy/` | the shadow policy's verdicts | [07-gates.md](07-gates.md) |
| `calibration/findings.yaml`, `calibration/guesses.yaml` | people's answers to judges' questions, for calibration | [07-gates.md](07-gates.md) |
| `approvals/<id>.yaml` | approval records: the green lights and the release approvals | [08-flows.md](08-flows.md), [13-targets-release.md](13-targets-release.md) |
| `approvers/<nnnn>.yaml` | the signed approvers chain (only when the project signs) | [13-targets-release.md](13-targets-release.md) |
| `changes/CH-<uuid>.yaml` | the flow record | [08-flows.md](08-flows.md) |
| `changes/CH-<uuid>/packets/` | every packet shown to a person, text and object, by hash | [07-gates.md](07-gates.md), [08-flows.md](08-flows.md) |
| `changes/CH-<uuid>/diff.patch`, `changes/CH-<uuid>/before-apply/` | a code flow's diff; people's code as it was before the apply | [08-flows.md](08-flows.md) |
| `followups/CH-<uuid>.yaml` | extensions a flow found missing (never applied) | [08-flows.md](08-flows.md) |
| `units/<target>.yaml`, `units/<target>/` | records of code people wrote and that stays (copies, proposals, the ladder log) | [09-generation.md](09-generation.md) |
| `reports/` | reports: G0 evaluation, generation, trace, parity, impact, cold proof, the trace matrix export | [07-gates.md](07-gates.md), [09-generation.md](09-generation.md), [12-eval.md](12-eval.md) |
| `evals/` | the G0 baseline, the project's cases, canary results | [12-eval.md](12-eval.md) |
| `release/<app>/<nnnn>.yaml` | the release record chain | [13-targets-release.md](13-targets-release.md) |

### `.sherpa/`: machine files

| Path | Holds | Detail |
|---|---|---|
| `lock` | the writer lock and its holder's description | FS-REC-16 |
| `apply/` | an apply in progress: staged files and its journal | FS-REC-17 |
| `cache/calls/` | the model call cache | [11-models.md](11-models.md) |
| `cache/checks/` | per-file results of read, validate and check, by content hash | [02-ir.md](02-ir.md) |
| `cache/units/`, `cache/slices/` | generation caches | [09-generation.md](09-generation.md) |
| `cache/build/<target>/` | build products of the native tools | [09-generation.md](09-generation.md) |
| `cache/staging/<flow>/` | the staging copy of a flow after its green light | [08-flows.md](08-flows.md) |
| `cache/eval/<run ID>/` | an eval run's copies' call caches and finished repetitions, for resuming the run (SP-C, 2026-12-17: Q-EVAL-4) | [12-eval.md](12-eval.md) FS-EVAL-22 |
| `runs/<run>.jsonl` | run logs: every call, cost, tool run, gate and step | [11-models.md](11-models.md) |
| `run/` | the local server's socket `server.sock` and its description `server.json` while it lives (added 2026-12-18, Q-PROTO-2) | [14-protocol.md](14-protocol.md) FS-PROTO-14 |
| `**/*.sherpa-tmp` | a write in progress | FS-REC-15 |

> **Note 2026-12-18 (M9, Q-PROTO-2 of [14-protocol.md](14-protocol.md)):** `run/` is a machine path added to this map for the local server; `.sherpa/.gitignore` lists it with the others, and `gc` never removes it while its server lives.

### Outside the project

| Path | Holds | Who writes | Detail |
|---|---|---|---|
| settings folder (`~/.config/sherpa/` or `$SHERPA_HOME`) | the person's and the machine's settings, secret references, trusted roots, per-project machine values | the engine, on a person's command | [13-targets-release.md](13-targets-release.md) |
| `.git/hooks/pre-commit` | the drift hook | the engine, only on `hook install` | [09-generation.md](09-generation.md) |

## Rules

### Ownership

#### FS-REC-01 The engine writes only the paths of the map

Every file the engine creates, changes or removes under a project is at a path of the map above. Outside the project it writes only the settings folder and, on `hook install`, the git hook. A file under `.sherpa/` that matches no path of the map is reported by `check` as `record/unknown` (a warning) and is never read as input.

- **Source:** old docs `docs/sherpa.md` §2.2 (the map of `.sherpa/`); new (plan §3.10).
- **Acceptance:**
  - `fs_rec_01_writes_stay_in_the_map`: *Given* the reference app, *when* a creation flow runs to `done` and every write command runs once, *then* every path created or changed matches a path of the map.
  - `fs_rec_01_unknown_file_is_reported_and_ignored`: *Given* a file `.sherpa/notes.txt`, *when* `check` runs, *then* it reports `record/unknown` at that path and no result depends on the file.

#### FS-REC-02 Every path has one class, and git ignores exactly the machine files

Each path of the map is committed, machine or human, never two. The engine keeps `.sherpa/.gitignore` listing exactly the machine paths of the map, and rewrites it when it differs. Deleting every machine file changes no committed record and no result a gate computes.

> **Note 2026-12-18 (M9):** `.sherpa/.gitignore` lists each machine path relative to `.sherpa/` with a leading `/` (folders end with `/`) and `*.sherpa-tmp`. `init` writes it; every bound write rewrites it when it differs. `init`'s `config.yaml` is `targets: []`, the empty list of 13 FS-REL-01 (a person adds the targets).

- **Source:** P-C; S5-05; old repository `.gitignore` (cache, runs, lock, temporary files, apply folders, written by hand); new (plan §3.10).
- **Acceptance:**
  - `fs_rec_02_gitignore_lists_machine_paths`: *Given* a new project, *when* `init` runs, *then* `.sherpa/.gitignore` lists exactly the machine paths of the map.
  - `fs_rec_02_machine_files_change_no_result`: *Given* a project after a flow to `done`, *when* every machine file is deleted and every gate is computed again with a provider that refuses every call, *then* the results equal those before.

#### FS-REC-03 Human files are read, never rewritten

The engine never changes `.sherpa/config.yaml`, team rules, project profiles, installed packs or anything under `native/`. It may create `config.yaml` once, when `init` makes a project that has none, and writes an installed pack only on `pack install` ([10-packs.md](10-packs.md) FS-PACK-02). It reads human files with the strict reader (FS-REC-06) and reports their problems as diagnostics with positions.

- **Source:** plan §3.6 and Q7; decision 0180 (people's code is never overwritten); observed behaviour (tag `ts-oracle-2`, `src/core`): no core module writes a path under `native/`.
- **Acceptance:**
  - `fs_rec_03_human_files_keep_their_bytes`: *Given* a project with a commented `config.yaml`, a team rule and a port module under `native/`, *when* a flow runs to `done` and a project-scope setting is set, *then* the three keep their bytes.
  - `fs_rec_03_init_creates_config_once`: *Given* a folder with no project, *when* `init` runs twice, *then* `config.yaml` is created by the first and unchanged by the second.

#### FS-REC-04 Values the engine sets go to `.sherpa/settings.yaml`

A project value set by a command (a project-scope target setting, the signing mode set by a command) is written to `.sherpa/settings.yaml`, a committed record. A key that is set in both `config.yaml` and `settings.yaml` is refused (`settings/duplicate`, exit 5) by the command that would set it, and reported by `check` if it is found.

- **Source:** plan §3.6 and Q7.
- **Acceptance:**
  - `fs_rec_04_setting_goes_to_settings_file`: *Given* a project, *when* a project-scope target setting is set, *then* `settings.yaml` holds it and `config.yaml` is unchanged.
  - `fs_rec_04_duplicate_key_is_refused`: *Given* `config.yaml` that sets the same setting, *when* the command sets it, *then* it is refused with `settings/duplicate`, exit 5.

### Formats

#### FS-REC-05 Committed YAML records are written in one canonical form

Every committed YAML record (IR files included) is written by one writer, whose output for a value is fixed:

- UTF-8 with no byte-order mark; lines end with LF; the file ends with one LF; one document with no `---` or `...` marker; no comment, anchor, alias or tag.
- Block style for non-empty mappings and sequences, indented by two spaces, a sequence under a key indented by two; an empty mapping is `{}` and an empty sequence `[]`.
- Keys of a typed record in the order its type declares; keys of a map whose keys are data sorted by Unicode scalar value.
- An optional field with no value is omitted.
- A string is plain when it reads back as the same string under the YAML 1.2 core schema; otherwise it is double-quoted with escapes; a string with a line break is a literal block whose chomping indicator keeps its trailing line breaks exactly, unless it holds a character a literal block cannot carry, when it is double-quoted.
- Integers in decimal; floats in the shortest form that reads back as the same double; `true` and `false`; no line is wrapped.

Two writes of one value give the same bytes on every machine.

- **Source:** plan §3.6 (own writer, block style, fixed quoting, literal blocks), §3.2 (IR files are canonical emissions); new.
- **Acceptance:**
  - `fs_rec_05_writer_output_is_fixed`: *Given* a set of values covering each case of the list (snapshot), *when* each is written, *then* the bytes equal the reviewed snapshot.
  - `fs_rec_05_map_keys_sort_by_scalar_value`: *Given* a map with keys `b`, `B`, `é`, `a`, *when* it is written, *then* the keys appear as `B`, `a`, `b`, `é`.

#### FS-REC-06 Records read strictly, and reading what was written gives the value back

The engine reads every YAML file (records and human files) with one strict reader: a duplicate key, an anchor, an alias, a tag, a second document or a syntax error is a diagnostic at its position, and the file is not used. For every value `v` a record can hold, read(write(v)) = v; for every canonical text `t`, write(read(t)) = t.

- **Source:** plan §3.6, §4.2; decision 0191 (the YAML rules `yaml/duplicate-key`, `yaml/multiple-documents`, `yaml/syntax`); decision 0207 (`saphyr-parser` reports these as events).
- **Acceptance:**
  - `fs_rec_06_round_trip_property`: *Given* generated values of every record type, *when* each is written then read, *then* the value read equals the value written.
  - `fs_rec_06_duplicate_key_is_refused`: *Given* a record with a duplicate key, *when* it is read, *then* it reports `yaml/duplicate-key` at the second key and is not used.

#### FS-REC-07 A committed record that is not canonical is reported

When a committed YAML record's bytes differ from the canonical form of its own data (it was edited outside the engine, or a merge was resolved by hand), `check` reports `record/not-canonical` at the file, and a gate that would read it as input does not pass its layer. For IR drafts the stronger rule `ir/hand-edited` applies ([06-ir-writing.md](06-ir-writing.md)).

- **Source:** new (plan §3.2 extends the hand-edit check to canonical bytes; principle FS-PRIN-03).
- **Acceptance:**
  - `fs_rec_07_reformatted_record_is_reported`: *Given* a finding record re-indented by hand with its data unchanged, *when* `check` runs, *then* it reports `record/not-canonical` for that file.
  - `fs_rec_07_gate_refuses_non_canonical_input`: *Given* the same file, *when* the gate that reads it runs, *then* the layer that reads it does not pass and names the file.

#### FS-REC-08 Committed JSON files are written in one canonical form

A committed JSON file (the generation lock, stored oracles) is written with object members in RFC 8785 order, two-space indentation, one member or element per line, numbers in RFC 8785 form, and one final LF. Its value is the same as its RFC 8785 canonical JSON, so its value hash does not depend on the layout.

- **Source:** plan §3.8; new.
- **Acceptance:**
  - `fs_rec_08_json_layout_is_fixed`: *Given* a value with nested objects, arrays and numbers, *when* it is written, *then* the bytes equal the snapshot, and parsing them gives the value back.

#### FS-REC-09 Logs are JSON Lines appended in whole lines

A log (recorded operations, run logs, the ladder log) holds one record per line, each line the RFC 8785 canonical JSON of the record followed by LF. A record is appended whole and the file is synced before the append returns. A last line with no LF (a torn line, as a crash leaves it) is not a record: readers ignore it, and the next append cuts it before writing.

- **Source:** decision 0182; S1-00; observed behaviour (tag `ts-oracle-2`, `src/core/store.ts`): a torn last line is cut to the last LF before the next append and left out by readers.
- **Acceptance:**
  - `fs_rec_09_torn_line_is_ignored`: *Given* a log with two records and a third line cut in the middle, *when* it is read, *then* two records are returned.
  - `fs_rec_09_torn_line_is_cut_before_append`: *Given* the same log, *when* a record is appended, *then* the file holds three whole lines and no part of the torn one.

### Identity and hashes

#### FS-REC-10 Record IDs are UUIDv7 with a readable prefix

A record ID is a prefix, a hyphen and a UUIDv7 (RFC 9562) in lowercase hyphenated form, for example `CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f`. The prefixes are: `CH` flow, `D` decision, `Q` question to a person, `F` finding, `GL` green light, `A` other act, `RL` release approval. An area file that needs another prefix adds it to this list. Every parser accepts only this form for an ID of a given kind, and refuses any other form (`id/malformed`, exit 2 for a parameter, a diagnostic for a record). IDs local to one document (brief entries such as `R-n`, IR element IDs) are not record IDs and are specified with their document ([05-interview-brief.md](05-interview-brief.md), [02-ir.md](02-ir.md)).

- **Source:** S6-08; OD-14, OD-24, OD-30; plan §3.8.
- **Acceptance:**
  - `fs_rec_10_two_branches_never_collide`: *Given* two clones of one project, *when* each starts a flow and one is merged into the other, *then* the two flow records have different IDs and both load.
  - `fs_rec_10_old_form_is_refused`: *Given* a parameter `CH-1`, *when* `flow.status` is called with it, *then* it is refused with `id/malformed`, exit 2.

#### FS-REC-11 An ID is drawn once and lists are in time order

An ID is drawn when its record is born and never drawn again: a step run again, a gate run again on the same subject, or a resumed step keeps the IDs its first run gave (a finding is matched by its key, [07-gates.md](07-gates.md)). IDs drawn in one process sort in the order they were drawn, even under a standing clock (the monotonic method of RFC 9562 §6.2). Lists of records are ordered by the time they were opened, then by ID.

- **Source:** S6-08 (lists sort by `opened`); principle FS-PRIN-05; new.
- **Acceptance:**
  - `fs_rec_11_rerun_keeps_ids`: *Given* G2 run on a draft that produced two findings, *when* G2 runs again on the same draft, *then* the findings keep their IDs and the findings file's bytes are unchanged.
  - `fs_rec_11_ids_sort_in_draw_order`: *Given* a standing clock, *when* 1000 IDs are drawn, *then* they sort in the order they were drawn.

#### FS-REC-12 A title is always shown beside an ID

Every record with a record ID has a non-empty `title` in words a person reads. Every text the engine shows a person that names a record ID (messages, packets, the inbox, events meant for display) shows its title beside it.

- **Source:** S6-08; OD-14, OD-24.
- **Acceptance:**
  - `fs_rec_12_every_record_has_a_title`: *Given* the records of the reference app after its flows, *when* each record with an ID is read, *then* its title is not empty.
  - `fs_rec_12_messages_show_titles`: *Given* the message catalogue and every message parameter that is a record ID, *when* the catalogue is checked, *then* each such message also takes that record's title.

#### FS-REC-13 Hashes are SHA-256 of purpose-tagged canonical JSON

A value hash is SHA-256 over the RFC 8785 canonical JSON of an object with exactly two members, `purpose` and `value`: `purpose` is a tag `<name>/<n>` that names what is hashed and its format version (for example `ir-content/1`, `packet/1`, `unit-key/1`), and `value` is the typed value. It is written `sha256:` followed by 64 lowercase hex digits; a file name that needs a short form uses the first 12 hex digits. Two purposes never share a tag, and a change of what a purpose hashes changes its tag. The hash of a file's bytes, where a rule asks for one, is SHA-256 of the raw bytes written the same way, and appears only as a field of a typed value. Object members are ordered for hashing as RFC 8785 says (UTF-16 code units); this order is never shown to a person.

- **Source:** plan §3.8; decision 0207 (`serde_jcs` passes the RFC 8785 vectors).
- **Acceptance:**
  - `fs_rec_13_rfc_8785_vectors`: *Given* the test vectors of RFC 8785, *when* each is canonicalized, *then* the output equals the RFC's.
  - `fs_rec_13_purpose_separates_equal_values`: *Given* one value hashed under two purposes, *when* both hashes are computed, *then* they differ.
  - `fs_rec_13_key_order_does_not_matter`: *Given* two objects equal but for member order, *when* hashed under one purpose, *then* the hashes are equal.

#### FS-REC-14 Hashed data holds only safe numbers

An integer outside −(2⁵³−1)…2⁵³−1, or a float that is not finite, in a value to be hashed stops the operation with `hash/number-range` at the value's JSON Pointer (exit 1), and nothing is written. The IR and the expression profile bound their numbers so that this is found when a file is checked ([02-ir.md](02-ir.md), [03-expressions.md](03-expressions.md)).

- **Source:** decision 0207 (`serde_jcs` refuses an integer outside the safe range; `serde_json_canonicalizer` rounded silently and was rejected); plan §3.8.
- **Acceptance:**
  - `fs_rec_14_unsafe_integer_is_refused`: *Given* a value holding 9007199254740993, *when* it is hashed, *then* the operation fails with `hash/number-range` at its pointer and no file changes.

### Writing safely

#### FS-REC-15 Every file is written whole or not at all

The engine writes a file by writing a temporary file beside it (`.<name>.<random>.sherpa-tmp`), syncing it to disk, renaming it over the target, and syncing the folder. A process stopped at any point leaves the old file or the new one, never a part. A writer that takes the lock removes temporary files left by a dead writer. Logs follow FS-REC-09 instead.

- **Source:** S1-04; decision 0180; plan §1.3; observed behaviour (tag `ts-oracle-2`, `src/core/store.ts`): temporary file beside the target, then rename, with no sync.
- **Acceptance:**
  - `fs_rec_15_stop_before_rename_keeps_old_file`: *Given* a record with known bytes, *when* a rewrite is stopped by a failpoint after the temporary file is written and before the rename, *then* the record keeps its old bytes, and the next writer removes the temporary file.
  - `fs_rec_15_stop_after_rename_has_new_file`: *Given* the same record, *when* the failpoint is after the rename, *then* the record has the new bytes whole.

#### FS-REC-16 One writer: an advisory lock on `.sherpa/lock`

Every write (a CLI command that writes, or one write the server runs from its queue) takes an exclusive advisory lock of the operating system on `.sherpa/lock` before it reads the project to change it, and holds it until its last write. The server takes it per write, not for its lifetime, so a CLI can write between two calls. The lock is taken without waiting: if another process holds it, the write stops with exit 4 (`write/locked`) and names the holder (process, host, command, start time) from the description the holder wrote into the file; correctness never depends on that description. The lock file is never deleted. The kernel releases the lock when the holder dies, however it dies, so a dead holder never blocks: there is no takeover and no process probing. Reads never take the lock. Taking the lock first finishes a pending apply (FS-REC-17) and removes stray temporary files.

- **Source:** S1-04; decision 0180; plan §1.3, §3.10; decision 0207 (`File::try_lock`: a second open is refused, the kernel releases the lock on SIGKILL); observed behaviour (tag `ts-oracle-2`, `src/core/lock.ts`): a swap left part way is finished when the lock is taken.
- **Acceptance:**
  - `fs_rec_16_second_writer_is_locked`: *Given* a process holding the lock while running `flow next`, *when* another process runs a write, *then* it exits 4 with `write/locked` and the holder's command, and changes nothing.
  - `fs_rec_16_killed_holder_never_blocks`: *Given* a child process holding the lock, *when* it is killed with SIGKILL, *then* the next write takes the lock at once.
  - `fs_rec_16_reads_ignore_the_lock`: *Given* a held lock, *when* a read runs, *then* it answers without waiting.
  - `fs_rec_16_two_writers_never_both_hold`: *Given* many processes racing to write, *when* they run, *then* at no time do two of them hold the lock (property).

#### FS-REC-17 An apply is journaled: before the journal nothing, after it everything

Everything a flow computes after its green light, and every other multi-file change of a flow (a refactoring), is computed in a staging copy and then applied:

1. the files that differ are copied into `.sherpa/apply/`;
2. a journal naming every file to write (with its hash) and every file to remove, the flow record first, is written whole (FS-REC-15);
3. each file is renamed into place and each removal made, in the journal's order;
4. the journal, then the folder, are removed.

A process that stops before the journal is written leaves the project untouched; the next writer removes the folder. A process that stops after it leaves an apply that the next writer finishes before anything else, skipping a file whose target already has the journal's hash. A read that finds a pending apply reports it (`apply/pending`) and writes nothing.

- **Source:** S1-02; decision 0180; plan §3.10; observed behaviour (tag `ts-oracle-2`, `src/core/swap.ts`): the change record lands first, removals are journaled with writes, the next lock holder finishes or drops the swap.
- **Acceptance:**
  - `fs_rec_17_stop_before_journal_changes_nothing`: *Given* a flow at its green light, *when* the apply is stopped before the journal is written, *then* the project is byte-identical to before and the next writer removes `.sherpa/apply/`.
  - `fs_rec_17_stop_after_journal_is_finished`: *Given* the same flow, *when* the apply is stopped after its third rename, *then* the next writer finishes it and the project equals an unstopped apply.
  - `fs_rec_17_any_kill_point_is_before_or_after`: *Given* every failpoint of an apply, *when* each is hit and the next writer runs, *then* the project equals either the state before the apply or the state after it (property).
  - `fs_rec_17_read_reports_pending_apply`: *Given* a stopped apply with its journal, *when* a read of the workspace runs, *then* it reports `apply/pending` and no file changes.

#### FS-REC-18 Gate inputs come only from committed records

A gate, the policy, the readiness of the green light and every count they use (reviews spent, iterations, stops) read committed records, IR files, packs and settings only, never a machine file. What a gate needs to know about a run (a review count, a stop) is written to a committed record when it happens.

- **Source:** S5-05; plan §3.10, §3.12.
- **Acceptance:**
  - `fs_rec_18_clean_clone_computes_same_gates`: *Given* a project whose G2 ran three reviews on a draft, *when* it is cloned without machine files and G2's status and the policy are computed, *then* the review count and every policy condition equal the original machine's.

### Retention

#### FS-REC-19 `gc.plan` says what `gc` would remove

`gc.plan` is a read: it lists each machine file `gc` would remove, with its size, its age and the limit it passed, and the total. It removes nothing.

- **Source:** S6-04; OD-19.
- **Acceptance:**
  - `fs_rec_19_plan_removes_nothing`: *Given* a cache with entries past their age, *when* `gc.plan` runs, *then* it lists them with their sizes and the tree is unchanged.

#### FS-REC-20 `gc` removes only machine files past their limits

`gc` is a write. It removes call and check cache entries and eval run folders (`cache/eval/`) not used for 30 days, then the least recently used entries while the cache is over 2 GB; run logs older than 90 days; and staging copies of flows that are done or closed. The limits are machine settings, with these defaults. It never removes a committed record or a human file, and never a cache entry used by a flow that is not done or closed (so a resumed step still answers from the cache).

- **Source:** S6-04; OD-19 (30 days and 2 GB for the cache, 90 days for run logs); principle FS-PRIN-14; eval run folders (SP-C, 2026-12-17: Q-EVAL-4 of [12-eval.md](12-eval.md)).
- **Acceptance:**
  - `fs_rec_20_committed_records_untouched`: *Given* a project with old committed records and old machine files, *when* `gc` runs, *then* every committed record and human file keeps its bytes and only machine files past their limits are gone.
  - `fs_rec_20_size_limit_removes_least_recent`: *Given* a cache over its size limit, *when* `gc` runs, *then* the least recently used entries are removed until it is under the limit.
  - `fs_rec_20_open_flow_cache_is_kept`: *Given* an open flow whose step answered a call 40 days ago, *when* `gc` runs, *then* that cache entry stays and the step resumed calls no model.

### Time and randomness for tests

#### FS-REC-21 A fixed clock for tests

Times in records are RFC 3339 in UTC with milliseconds and `Z`. With `--now <time>` or `SHERPA_NOW`, the engine's clock stands at that instant for the whole process. A standing clock is accepted only when the model provider is scripted or recorded; with a real provider the command is refused (`clock/real-provider`, exit 5), so no act can be backdated on a real project.

- **Source:** decisions 0174, 0195; OD-4; plan §3.8; old docs `docs/sherpa.md` §1.2.
- **Acceptance:**
  - `fs_rec_21_clock_stands`: *Given* `--now 2026-12-24T10:00:00.000Z` and a recorded provider, *when* a flow step writes several records, *then* every time written is that instant.
  - `fs_rec_21_real_provider_refuses_clock`: *Given* `--now` and the real provider, *when* any command runs, *then* it is refused with `clock/real-provider`, exit 5.

#### FS-REC-22 A seeded source for IDs and random values

With `SHERPA_SEED=<n>`, on the same terms as `--now`, every random value the engine draws (the random bits of record IDs, names of temporary files and staging copies) comes from a generator seeded with `n`. With a standing clock and a seed, two runs of the same commands draw the same IDs. Values that must be reproducible without a seed (walk seeds, labels of model calls) are derived from content, never drawn ([04-semantics.md](04-semantics.md), [11-models.md](11-models.md)).

- **Source:** decision 0190 (R0-04, seeded randomness on the terms of `--now`); S6-08; plan §3.8.
- **Acceptance:**
  - `fs_rec_22_seed_reproduces_ids`: *Given* two equal copies, the same `--now`, `SHERPA_SEED=7` and a recorded provider, *when* the same flow starts on each, *then* the two flow IDs are equal.
  - `fs_rec_22_no_seed_draws_fresh_ids`: *Given* the same copies with no seed, *when* the flow starts on each, *then* the IDs differ.

## Deliberate differences

- **Record IDs** are `CH-<uuid>`, `D-<uuid>`, … (UUIDv7) instead of `CH-n` and `D-nnn` counted on the local disk; old forms are refused. Reason: S6-08 (collisions across branches), OD-30.
- **Every hash changes:** value hashes are purpose-tagged RFC 8785 JSON, so no old hash (IR, packet, unit key, lock) is valid. Reason: plan §3.8, decision 0206 (Notes and compatibility dropped).
- **One canonical YAML writer** replaces a general YAML library's output; records carry no comment (the old flow record had a "do not edit" header). Reason: plan §3.6, Q7.
- **Committed JSON** has one fixed layout in RFC 8785 member order (FS-REC-08). Reason: stable bytes and reviewable diffs.
- **Non-canonical committed records are reported** (`record/not-canonical`) and refused as gate input; unknown files under `.sherpa/` are reported. Reason: only the engine writes records (FS-PRIN-03); the old engine checked this for IR drafts only.
- **Writes are synced** (file and folder) before and after the rename. Reason: a rename without sync can be lost on power failure; the old engine did not sync.
- **The writer lock** is an OS advisory lock on `.sherpa/lock`, released by the kernel, with no PID probe or takeover, instead of `.sherpa/.lock` made with O_EXCL and taken over when its PID is gone. Reason: plan §1.3, decision 0207.
- **The apply** has one folder, `.sherpa/apply/`, instead of `.sherpa/changes/<id>/apply/`, and a read reports a pending apply (`apply/pending`) instead of showing a half-applied project silently. Reason: one writer means one apply at a time; 0182 listed the silent read as not done.
- **Engine-set values** go to `.sherpa/settings.yaml`; the old `target link --per-project` rewrote `config.yaml`. Reason: plan Q7.
- **`.sherpa/ratified.yaml` is gone,** with ratification of unsigned old records. Reason: no old records exist (OD-30).
- **`.sherpa/.gitignore` is kept by the engine** instead of a repository `.gitignore` written by hand. Reason: the machine/committed split is part of the map.
- **Brief chain files** are named by link kind (`<brief>.<n>.<kind>.yaml`) instead of `<brief>.interview.yaml` and `<brief>.<n>.interview.yaml`. Reason: CR-1.1 (typed links).
- **`gc` and `gc.plan` are new.** Reason: S6-04.
- **The standing clock and the seed are refused with a real provider,** instead of being refused on the Notes sample. Reason: Notes is dropped (0206); the protection against backdated acts stays.

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-A review); each is now part of the rules above. Questions that two files asked are answered once: Q-PRIN-2 = Q-IR-6 (a version opens only inside a flow), Q-REC-3 = Q-EXPR-1 (an `int` beyond ±(2⁵³−1) is refused), Q-IR-3 = Q-APP-3 (`modal` is a route kind), Q-IR-2 = Q-SEM-3 (pushed events stay declared and unconsumed in 1.0).

- **Q-REC-1** Stored oracles and the generation lock as canonical JSON (FS-REC-08), or as canonical YAML like every other record? **Recommendation:** JSON for these two (large, machine-read, hashed as JSON), YAML for the rest. Blocks FS-REC-08's scope only.
- **Q-REC-2** A record left non-canonical by a hand-resolved git merge: should the engine offer a write that rewrites it in canonical form when its data is valid? **Recommendation:** yes, a `records normalize` write that changes only layout and logs what it changed; never a silent rewrite. Blocks no rule; it adds one to [14-protocol.md](14-protocol.md).
- **Q-REC-3** The interpreter can compute a 64-bit integer outside ±2⁵³ in a scenario, which FS-REC-14 would refuse to hash in a stored oracle. **Recommendation:** the IR's integer type is bounded to the safe range and the interpreter reports leaving it as a scenario error ([03-expressions.md](03-expressions.md), [04-semantics.md](04-semantics.md)).
- **Q-REC-4** The `gc` limits: machine settings (as FS-REC-20 says) or the project's config? **Recommendation:** machine settings, since only machine files are concerned.
- **Q-REC-5** File-byte hashes are plain SHA-256 (verifiable with `shasum`) and appear only inside purpose-tagged values (FS-REC-13). Accept, or tag them too? **Recommendation:** accept.
