# M12: study before code

2026-12-12 · plan `docs/review/3-piano-rivisto.md` §5.1 and "M12" · stream D of `docs/parallel.md` (decisions 0090–0099) · follows M7 (`docs/m7/report-m7.md`). Runs in parallel with M8 (stream A, the loop of 2.4 and the diff reader) and before M13 (the Change object), so what needs either is a port here, filled by them.

[V] what I verified in the code; [P] what I propose.

## 1. Where each part of M12 touches the code

### 1.1 The ladder, in order, with its outcome recorded

- [V] There is no Change object yet (M13), no diff reader or backport loop (M8), no hook (M14). The token rung needs to know whether an edit is the value of an L2 token, and the backport rung needs M8's loop.
- [P] `src/core/hand/ladder.ts`: `climb(rungs)` tries the four rungs in their order (token, platform-only, backport, seed, unit), each a probe that answers `taken`, `refused` with why, or `unavailable`; it stops at the first taken and records every attempt in `.sherpa/units/ladder.yaml` (target, path, at, each rung with its outcome, the one chosen). The engine fills the probes of the seed and the unit (1.2, 1.3); the probes of token, platform-only and backport are given by the caller: M13's Change and M8's loop. Until they exist they answer `unavailable`, and the record says so. **Platform-only before M14** is a unit with reason `neutral`, as 5.1 says: the probe answers `refused` with "no hook yet (M14)" and the unit rung takes it with that reason.

### 1.2 The seed (rung 3): `origin: person` in the lock

- [V] The lock knows only what the engine wrote: an entry is `unit, ir, version, writer, input, validatedUnder, inputs, process, content, model` (`src/core/generate/write.ts:10-27`). A file whose bytes are not the lock's is `edited` (`write.ts:114-124`), and `generate --reuse` skips it (`src/core/api.ts:455-479`, `:469-471`).
- [P] A lock entry gains two optional fields, `origin: person` and `rung: seed | unit`. The record of the person's acceptance is `.sherpa/units/<target>.yaml` (one entry per file: unit, IR, rung, reason, owner, the hash of the body, the key it was validated under, the count of `keep`, the events) and the canonical copy is `.sherpa/units/<target>/<path>`, both committed (5.1: the copy is what the stub of 0035 is restored from). The entry is signed with `signAnswer` (`src/core/answers.ts`, roles owner or `platform-expert:<target>`), over target, path, unit, rung, reason, owner and body hash: a later program event (a renewal changes the key, not the bytes) does not touch what was signed.
- [P] Adoption, `sherpa hand adopt <path> --target <t> --rung seed|unit [--reason <r>] [--owner <id>] --key <file>`: only a model unit that is not a test (`plan.ts:15-41` `writer`, `test`); its IR's checks pass on the bytes on disk (`Implementer.check`, `src/core/generate/implement.ts:183-209`: format, `staticProblems`, lint, build, tests with the vectors and the walks); for a seed, also a cold generation of the IR outside the tree (`generateCold`, `api.ts:413-424`) passes, which is the proof that the IR suffices; it is thrown away.
- [P] Invariants: the seed is never input of `ir.write`, `ir.revise` or the scenario writer: a check on the assembled context refuses a path of a hand file or `.sherpa/units/` (`hand/context`), added to `reviseIr` and `repairDraft` (`src/core/spec/reviser.ts:136-141`, `:245-249`); the scenario writer already refuses `generated/`, `native/` and `.sherpa/units/` (`src/core/spec/scenarios.ts:89-94`). The implementer sees a hand file only as the previous file of minimal-diff: its stub stands in its place in the context of other units already (`implement.ts:126-134`), and the repair loop neither offers it to `write_unit` nor lets `read_file` read it (`implement.ts:213`, `:233-237`, `:271-273`).

### 1.3 The person unit (rung 4)

- [P] Reason required: `pack-gap`, `model-capability`, `platform-quirk`, `neutral`; `ir-gap` is refused and names the backport. Owner (who wrote it; by default the signer), a person of the approvers file.
- [P] **Cap**: `limits.personUnits` (config, additive; default 2) per IR and target. Over it, G4's layer 4 waits for a person (`hand/cap`) until an owner signs `sherpa hand cap <ir> --target <t>` for that count. After two `keep` on the same unit a third is refused, asking for extraction into a hook or L4, or adoption as a seed.
- [P] "Up to ~$1 of cold attempts with stronger models before accepting" is **not built** here (question 4): the unit rung records whether a cold attempt was made.

### 1.4 States, hook and CI

- [V] Six states today (`write.ts:106`), five reported by drift (`src/core/generate/drift.ts:40-47`); the hook and CI run `sherpa drift` (`api.ts:530-546`, `.github/workflows/ci.yml`), which blocks on `edited`, `missing`, `unknown` (`api.ts:513-517`); G3 refuses every state but `current` (`src/core/gates/g3.ts:101-111`); G4 layer 1 fails on all of drift (`src/core/gates/g4.ts:80-90`).
- [P] Three states more: `person` (hand bytes the lock and the signed record agree on, validated under the plan's key: passes the hook, G3 and G4 like `current`); `needs-revalidation` (hand bytes whose key changed: `generate` checks them; does not block a commit; fails G3 and G4); `in-change` (an edit declared with `sherpa hand declare <path>`, not adopted yet: does not block a commit; fails G3 and G4). A hand file whose bytes differ from its record, or whose record's signature does not hold, is `edited`: hook, CI, G3 and G4 fail.

### 1.5 Renewal and escalation, in `generate`

- [V] `materialize` turns a stale model file into its stub (`write.ts:140-172`, 0035); `implement` checks `revalidate` units on their bytes (`implement.ts:303-361`, 0045); the regions changed outside their element are advice (`implement.ts:383-390`, 0020).
- [P] `materialize` leaves `person` and `needs-revalidation` files alone. `implement` treats `person` as `current` (no call, no diff), and checks `needs-revalidation` files on their bytes:
  - passes: **renewal**. The lock's `validatedUnder` and the record's key become the plan's, with an event carrying the evidence (stage, tests run). No model call, no escalation.
  - a seed fails: **the IR wins**. The record is `stale` (state `stale`, never `current` again for those bytes), and the implementer writes the unit in minimal-diff with the seed as previous file. A region changed outside its changed element **blocks** for a seed (status `needs-human`, escalation `outside`), where for an engine file it is advice. Otherwise the file becomes the engine's and the record is retired.
  - a unit fails: **escalation**. The stub goes into the tree (the person's bytes stay in the canonical copy), the implementer writes a proposal in minimal-diff from them, checked in the tree and put aside under `.sherpa/units/<target>/proposals/`; the escalation (`keep`, `accept`, `adapt`, with the default `accept` when the proposal passes, else `adapt`) is opened in the record, the owner is told, and the IR's outcome is `needs-human` (exit 3 at the command). `sherpa hand decide <path> keep|accept|adapt --key`: `keep` puts the canonical copy back and is refused when it fails the checks; `accept` makes the proposal the engine's file; `adapt` takes what the person put in the tree, checked, signed again.

### 1.6 Counts

- [V] `status` reads the targets of `metricsOf` (`api.ts:374-379`, `src/core/metrics.ts:170-191`).
- [P] Per target, `hand: { seed, unit, byReason, escalations }` in `metrics`, hence in `status`.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M12 changes |
|---|---|---|
| 0020 lock and cache | Every file is the engine's; `edited` is refused | A file may be a person's, by a signed record: `origin: person` |
| 0020 minimal-diff | Regions changed outside their element are advice | On a seed they block and open an escalation |
| 0030 drift | Five states; hook and G4 | Three more: `person` (passes), `needs-revalidation` and `in-change` (pass the hook, fail G3 and G4) |
| 0035 stale units become stubs | Every stale model file | Not a hand file: a seed is written again from its bytes; a unit's stub comes only with an escalation |
| 0039 reuse | Takes model files by key | Takes no hand file (its bytes are not a model's output for that key) |
| 0045 revalidate | Only model files whose process changed | Hand files are checked again on any change of key (renewal) |

## 3. Questions whose answers change the work

1. **The cap per feature** (the plan leaves it to the owner). [Recommended] 2 per IR and target, `limits.personUnits`. An answer changes one default.
2. **`in-change` before the Change exists.** [Recommended] A declared edit (`hand declare`) passes the hook and fails G3 and G4, so an expert can commit work in progress on a branch; M13 replaces the declaration with the open Change. Alternative: no `in-change` until M13, and the hook refuses every hand edit; then the state and its test go.
3. **The seed needs the cold proof at adoption.** [Recommended] Yes: a cold generation of the IR outside the tree must pass, or the IR does not suffice and the file is a unit (or a backport). It costs one implementer call per model unit of the IR. Alternative: the cold proof only in M13's Verify; adoption is then free and a seed may hide a gap of the IR.
4. **Cold attempts with stronger models before a unit (~$1).** [Recommended] Deferred to M13, where budgets per Change exist (`budgets.change`); the ladder records whether it ran. Alternative: run `generate --cold` with `escalationImplementer` here, capped by `budgets.run`.
5. **Telling the owner.** [Recommended] Every event of a hand record is told through `notify.command` of the person's settings, as questions are (0053), by a `hand notify` beside `inbox notify`. Alternative: only list them (`hand list`).

Not blocking: I go on with every recommendation; an answer other than the recommended one changes only the part named.

## 4. What it costs

No model call: the tests use the stand-in and the build stand-ins; the plan's $3–6 is for M13's measurement on the sample.

## 5. Order of work

1. Tests first for the nine negative tests of the plan (§M12).
2. Lock fields, record, canonical copy, states; drift, G3, G4.
3. Adoption (seed, unit), the context guard, the ladder record.
4. Renewal and escalation in `generate`; `hand decide`; the cap.
5. Counts in `metrics` and `status`; decision 0090; full suite.

## 6. Where it stands (built on the recommendations, decision 0090)

Built: everything in §1 but question 4 (cold attempts with stronger models, deferred). Each question's alternative changes only this: (1) the default of `limits.personUnits`; (2) `in-change` and `hand declare` go, with one test; (3) `adopt` drops the cold proof (one line in `handAdopt`) and the seed tests lose their cold evidence; (4) a cold run with `escalationImplementer` before the unit rung, capped by `budgets.run`; (5) `hand notify` folds into `inbox notify`. Asked of the integrator: commands and RPC for `hand adopt|declare|decide|cap|list|notify`, exit 3 when `generate` ends with an escalation, one line in `generateReuse` (`api.ts`) to skip lock entries with `origin: person`, and README rows.
