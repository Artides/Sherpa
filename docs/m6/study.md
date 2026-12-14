# M6a: study before code

2026-12-11 · the report the brief asks for before any code (`docs/review/6-spec-brief.md`, "Start here"): where each part of M6a touches the code, what in it conflicts with a recorded decision, and the questions whose answers change the work. Branch `m6a`, from `review/plan` (closing pass, the owner's answers, the review).

**Precondition met.** Question 1 of `docs/review/4-decisioni.md` is answered yes (2026-12-11): a person may sign the behavior that scenarios express, rendered in words, and never reads or edits IR text to do it. The owner added that the IR stays readable, read-only, once the IDE that uses sherpa exists; that is `ir.read` in M15 and changes nothing in M6a.

Marks: **[V]** verified in the code or by running it; **[P]** what this report proposes.

## 1. Where each part of M6a touches the code

### 1.1 The reviser and its G0 case (R3)

- Today an IR draft changes in three ways: `writeIr` writes whole files from the brief (`src/core/spec/writer.ts`, `writeIr`, feedback is only the deterministic diagnostics [V]); programs change it (`writeLinks` for snapshots, the asset hash fill of 0044, `freezeIr` and `bumpIr` in `src/core/gates/freeze.ts` [V]); and anything else edits the YAML from outside. G2 findings are answered by an author through `finding accept|reject` (`api.findingAnswer`, `src/core/gates/findings.ts`) and the IR is fixed by hand [V].
- [P] New `src/core/spec/reviser.ts`: role `irReviser`, structured output `{ operations: [{file, op, at, yaml}], rejects: [{finding, evidence}], questions: [{finding, question, options, default}] }`. A program applies the operations by element path (the path of IDs of 0002) with the `yaml` library's document API, so comments and order survive; it refuses an operation on a frozen file, on a locked scenario (M7) or on a file outside the run's set. `reject` goes through the existing evidence check (0012). `needs-intent` becomes an open question, stored with the findings until R9 exists (M6b).
- [P] `writeIr` keeps its first attempt; from the second it sends the refused diagnostics to the reviser instead of asking for whole files again. One file at a time in freeze order is M7 (the brief puts `ir write` per file there).
- [P] G0 case `evals/cases/notes-revise-seeded.yaml`: a copy of the sample's feature with a known G2 finding; the reviser's patch is judged by the interpreter (the scenario the finding names must change outcome as expected) and by the deterministic layer. Labelled by a program, as the brief asks.

### 1.2 Provenance register and replay (R2)

- Name collision [V]: `src/core/ir/provenance.ts` already exists and means something else (the origin of an element: a decision, a rule, a citation). [P] The register is called the **operation log** in code (`src/core/ir/operations.ts`, `.sherpa/ir/operations/<ir>.jsonl`), and "provenance" stays the word in documents for both.
- [P] Each line: `{from, to, op, role?, model?, run?, at}`, where `op` is a patch of the reviser, a whole file of the writer, or a program operation by name and arguments (`link`, `fill-asset-hash`, `freeze`, `bump`). The chain of a draft starts at the hash of its frozen predecessor (after `bump`) or at nothing (a first write).
- [P] G2 layer 1 (`src/core/gates/g2.ts`, the deterministic layer) gets `ir/hand-edited` when the draft's hash is not the `to` of the last line. Frozen files are not checked: their hash is in the freeze record and the frozen copy.
- [P] `sherpa ir replay [<ir>]`: applies the recorded operations from the start of each chain, with a provider that refuses every call, and compares bytes. A CI step runs it. The limit goes into the decision as the brief states it.
- The sample's drafts: none today (all four files are frozen [V]); nothing to migrate.

### 1.3 Signed approvals and the approvers file (R7)

- Today: `recordApproval` takes `by: string` and refuses only an empty one (`src/core/gates/approvals.ts:34-35` [V]); `approve` runs the gate and records in one command (`freeze.ts:40-53` [V]); the record schema is `schemas/approval.schema.json` with `by` free (`additionalProperties: false` [V]).
- `ssh-keygen -Y sign|verify` is available here (OpenSSH on macOS) and on the CI image [V for this machine].
- [P] New `schemas/approvers.schema.json` and `.sherpa/approvers.yaml`: people, public keys, roles (`owner`, `port-owner:<port>`, `platform-expert:<target>`). New fields in the approval record: `signer` (key fingerprint), `signature` (the `ssh-keygen -Y sign` output over the canonical JSON of `{gate, artifact, artifactHash, packetHash, at}`), namespace `sherpa-approval`. `by` stays, as the name in the approvers file, checked against the key. `findApproval` (`approvals.ts:29-31`) accepts a record only when the signature verifies against a listed key whose role the gate allows.
- [P] Signing happens on the person's machine: `sherpa gate approve --packet <hash>` calls `ssh-keygen -Y sign -f <key>` (key from `--key` or the user's settings), so the private key never passes through the engine's files.
- [P] "A change to the approvers file counts only in a commit an owner signed": the engine reads `git log --format=%H -- .sherpa/approvers.yaml` and checks each commit with `git verify-commit` against an allowed-signers file built from the previous version of the approvers file. The first version must be signed by a key it lists (the root of trust). See question 3.
- [P] `approve --by policy@…` refused by the CLI and the API; only `freeze` writes a policy record, and in M6a nothing writes one yet (the policy is M7).
- Two test people: keys generated by the tests in temporary folders, never committed; the sample gets an approvers file with the owner's real public key(s) once given (question 2).

### 1.4 `gate packet` apart from `gate approve` (R7)

- Today `printGate` does not print the packet (`src/cli/main.ts:68-76` [V]) and `approve` re-runs the gate and records what it found (`freeze.ts:40-53` [V]).
- [P] `sherpa gate packet <gate> <artifact>`: runs the gate, prints the packet as today's G2/G3 packet (the behavior packet replaces it in M6b), and prints its hash. `sherpa gate approve <gate> <artifact> --packet <hash>`: runs the gate again, refuses when the packet's hash differs, then signs and records. The old `approve … --by` form is removed. Server methods follow (0033 parity test).

### 1.5 The lock: body hash, `inputs` and `process`, revalidation, migration, `--cold` (D3)

- Today [V]: the lock entry has `input` (the unit key) and `content` (sha256 of the whole file, header included) (`src/core/generate/write.ts`, `entryOf`); `stateOf` compares the whole-file hash and the key (`write.ts:63-71`); a model unit's key is `hashOf({slice, stub, pack, path, implementer, wire})` (`plan.ts:189`); the header stamp carries `ir <id>@<version>` and the key prefix (`plan.ts:192`); when a model unit is `current`, `restamp` rewrites the header and re-records the content hash (`implement.ts:155-163`, `285-289`), so a version bump changes `content` and therefore `codeHashOf` (`g3.ts:55-59`), which voids the G3 approval.
- [P] `content` becomes the hash of the body (the file without its first line, when that line is the pack's header). `stateOf`, `materialize`, `recordModelUnit`, drift (`src/core/generate/drift.ts`) and `codeHashOf` use it.
- [P] `Unit` gets `inputs` and `process`; `key = hashOf({inputs, process})`. For a model unit, `inputs = hashOf({slice, stub, path, wire})` and `process = hashOf({implementer, pack})`. For template and data units both halves are recorded too, but they have no revalidate state (a program writes them; the same rule as today).
- [P] Lock entry: `input`, `validatedUnder`, `inputs`, `process`, `content`. States: `current` (key = `validatedUnder`), `revalidate` (`inputs` equal, `process` different), `stale` (`inputs` different), `stub`, `missing`, `edited`. The implementer handles `revalidate` before `stale`: checks on the existing bytes; on a pass `validatedUnder = key` and the cache entry is copied under the new key; on a failure the unit is `stale`.
- The G3 verifier "on the changed checklist entries": G3 layer 3 today reads a whole checklist per IR × target (`g3.ts`) [V]. [P] Revalidation runs build, tests and static problems in M6a; the verifier part (changed entries, or the whole list over 30%) needs the checklist diffed by entry, which M6a builds as a function and tests, and which runs for real when a guide changes.
- [P] `sherpa lock migrate`: for each lock, rewrites `content` as the body hash, writes `inputs`, `process` and `validatedUnder = input`; refuses when a file's whole-file hash does not match today's `content` (an edited file is not silently blessed).
- [P] `generate --cold`: skips the unit cache (`cachePath`, `implement.ts`) and the call cache (`Paths.callCache`), writes into a temporary copy, never into the tree, and reports the outcome per unit.
- What migration changes for approvals: the G3 code hash changes definition, so the sample's eight G3 approvals no longer match. The plan redoes them once, at the end of M6b. Until then G4 on the sample says "G3 approvals open" (question 4).

### 1.6 Configuration schema: new roles and budgets

- [V] `schemas/config.schema.json`: `roles` has seven required roles and `additionalProperties: false`; `budgets` has `run`, `ir`, `gate`, all required, `additionalProperties: false`.
- [P] Add optional roles `irReviser`, `scenarioWriter`, `diffReader` (optional, so existing configs stay valid; a call to a role that is not configured is refused with the role's name), and optional `budgets.change: {soft, hard, softHighRisk, hardHighRisk}`. The sample's config gets `irReviser` (Opus 5.5, high, as the plan's table) and the budgets. Only the reviser is called in M6a.

### 1.7 The returned model ID

- [V] `claude -p --output-format json` returns `modelUsage`, an object keyed by the model ID that answered (checked here with Haiku 5.5: `modelUsage: ["claude-haiku-5-5"]`; no top-level `model` field). The provider ignores it today (`src/core/model/claude-code.ts`, `read`). The `anthropic` and `openai-compatible` providers get a `model` field in the response from the API.
- [P] `ProviderResult` gets `model?: string`; each provider fills it; the runner fails the call when it is present and differs from the pinned ID. For `claude-code`: fail when the pinned ID is not among the keys of `modelUsage`, or when another key is present (the command may use a second model for its own work; if that happens the check would fail every call, so the first real run tells; see question 5). When a provider returns no ID, the run log says `model: unreported` and the check does not exist for that provider, as the plan states.

## 2. Conflicts with recorded decisions

Each is superseded by a new decision from 0045 on, which says what changed and why.

| Decision | What it says | What M6a changes |
|---|---|---|
| 0020, unit keys and the lock | "A file is `current` only if its content has the hash of the lock and the lock has the key of the plan"; four other states | The hash is of the body; `current` means the key is `validatedUnder`; a fifth state, `revalidate`. The key keeps its value: [P] `inputs` = slice (with the interface snapshots it holds), stub, path, wire; `process` = the implementer key (model, prompt with `ir-semantics`, pack guide, code rules, team rules) and the pack version. `effort` and the provider go to the G0 fingerprint and to the lock entry, not to the key, as the brief says |
| 0022, G3 | "The approval is bound to the hash of the lock entries of the files" | The same binding, on body hashes: a version bump no longer voids it |
| 0035, stale model units become stubs | A model-written file whose inputs changed is replaced by its stub | Only when `inputs` changed; when only `process` changed the bytes stay and are revalidated |
| 0030, drift and hook | Five states, G4 layer 1 fails on all five | [P] `revalidate` fails G3 and G4 like `stale` (the code is not validated under the current key) and does not block a commit, like code waiting for `generate` |
| 0015, approvals; 0032, `eval --accept --by`; 0039, `demo.sh --by` | An approval records who approved, by a free name | A signature by a listed key with a role; the name is checked against the key. `demo.sh` makes a throwaway key and approvers file in its copy |
| 0016 and 0036 | Freezing writes the approval's ID into the file; the sample's G1 and G2 approvals are by the fixture persona "sample developer", the eight G3 ones by Claudio Pisanu | None of them is signed. The brief says nothing on records made before M6a: question 2 |
| 0021, the implementer loop | "`native/`, the IR, the tests, the packs and the rules are not writable by any model role" | Wording only: the reviser writes no file; a program applies its operations. The writer already writes IR files (0044) |
| 0032, G0 | Case kinds `generate`, `verifier`, `probe`, scored by a pattern on finding IDs | [P] A new kind, `revise`: the case gives a draft and findings; a program scores the reviser's answer (the operations apply, the deterministic layer passes, the interpreter gives the expected outcome on the named scenario; or the expected `reject` / `needs-intent`) |

Two gaps in the brief, with what I would do:

- **Parts of an IR without an ID** (`risk`, `ladder`, `requires`) and **the catalog of texts** (`strings/<name>.csv`, written by the writer since 0044) have no element address under 0002. [P] `at` is a path of keys and IDs from the top of the file (`risk`, `ladder/L3`, `screens/noteList/nodes/title`); a catalog row is addressed by `strings/<name>.csv` and its key. Both are recorded in the operation log like any other operation.
- **"The lock's provenance"** and the IR's `origin` (0002) are different things that the brief also calls provenance, and M12's `origin: person` would collide with the IR word. [P] In the lock the field is `by: person | model | program`.

## 3. Questions whose answers change the work

1. **Who signs, with which keys.** The sample needs `.sherpa/approvers.yaml` with real people: name, SSH public key, roles. Who is `owner` (you; Claudio Pisanu, who gave the G3 approvals)? Who is `platform-expert:ios` and `platform-expert:android`? Send the public keys (`~/.ssh/id_ed25519.pub` or the key you choose); never a private one. Without them I build and test everything with generated test keys and leave the sample's file with a placeholder that every approval fails on.
2. **Approvals made before M6a** (G1 and G2 by "sample developer", eight G3 by Claudio Pisanu, the G0 baseline). Unsigned, they will be refused. [Recommended] An owner signs once a ratification record listing their hashes (`sherpa approvals ratify`); they are then accepted as `legacy` and every new one must be signed. The G3 ones are redone in M6b anyway. Alternative: no ratification, and the sample stays unapproved at G1 and G2 until its files are frozen again through the new flow (M7).
3. **The approvers file and signed commits.** The brief makes a change to the approvers file count only in a commit an owner signed. That needs git commit signing with SSH on every owner's machine (`gpg.format ssh`, `user.signingkey`), and a root of trust: the first version must be signed by a key it lists. Is that set up, or acceptable to set up? [Alternative] The file carries its own signature by an owner of the previous version, checked by the engine without git; simpler, and it does not depend on how commits are made.
4. **Which other `--by` become signatures in M6a.** [Recommended] Gate approvals (G1, G2, G3) and the G0 baseline (`eval --accept`), which the brief names. The person's answers (`finding uphold|dismiss`, `question close`, `decision add`) become signed in M6b, with the inbox and the conventions, which change how they are given.
5. **The G4 of the sample between M6a and M6b.** After the lock migration the eight G3 approvals no longer match, as the plan says, and they are redone once at the end of M6b. Until then `gate run G4 notes.app` reports them open. Fine?

**Answers, 2026-12-11.** The owner approved this report and chose the recommendation on questions 2 to 5: a one-time ratification of the approvals made before M6a, signed by an owner; an approvers file that carries its own signature by an owner of its previous version, checked without git (instead of signed commits); signatures in M6a for gate approvals and the G0 baseline, the person's answers in M6b; the sample's G3 approvals redone once, at the end of M6b. Question 1 (keys and roles) stays open: the work goes on with generated test keys.

Not a question, a fact: the push of `review/plan` failed (the GitHub login on this machine, `michele-manco_amplifon`, has no write access to `Artides/Sherpa`). Nothing of M6a needs the remote; the CI job of the replay is written but cannot run until it is pushed.

## 4. Order of work

Tests first for gates, provenance and approvals, as the brief says. [P] Order: (1) body hash and lock fields, `stateOf`, migration, with the negative tests on header-only edits; (2) revalidation and `--cold`; (3) approvals: approvers file, signing, verification, `gate packet` / `gate approve --packet`, refusals; (4) operation log and `ir/hand-edited`, replay; (5) the reviser, its operations and its G0 case; (6) config schema, model ID check. Each step keeps `npm test` green; the decisions go in 0045 onwards.
