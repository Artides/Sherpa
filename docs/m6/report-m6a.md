# M6a: stop report

2026-12-12 · branch `m6a`, commits `06edddf`, `40abc86`, `b78e89f`, `222ed12` (local, not pushed) · brief: `docs/review/6-spec-brief.md` · study and answers: `docs/m6/study.md`

## What was built

| Part of the brief | Where | Decision |
| --- | --- | --- |
| Body hash, `inputs`/`process`, `validatedUnder`, the `revalidate` state, `sherpa lock migrate`, `generate --cold` | `src/core/generate/{write,plan,implement,drift}.ts`, `src/core/api.ts` | 0045 |
| Signed approvals, the approvers chain, `gate packet` / `gate approve --packet`, signed G0 baseline, one ratification of what came before | `src/core/{signing,approvers}.ts`, `src/core/gates/approvals.ts`, `src/core/eval/run.ts` | 0046 |
| The operation log of drafts, `ir/hand-edited` in G2, `sherpa ir replay`, its CI step | `src/core/ir/operations.ts`, `src/core/gates/g2.ts`, `.github/workflows/ci.yml` | 0047 |
| The `irReviser` role, `sherpa ir revise`, the G0 case `notes-revise-seeded` (kind `revise`) | `src/core/spec/reviser.ts`, `prompts/ir-reviser.md`, `evals/cases/notes-revise-seeded.yaml` | 0048 |
| Config schema: `irReviser`, `scenarioWriter`, `diffReader`, `budgets.change`; the model ID check | `schemas/config.schema.json`, `src/core/model/*.ts` | 0049 |

Every command is in the CLI, the JSON-RPC server and the README (the docs test checks that).

## The acceptance criteria

| Criterion | Status | How it was checked |
| --- | --- | --- |
| The replay passes | Met | `test/operations.test.ts` (writer, links, bump, freeze, a hand edit, a forged log); `sherpa ir replay --root examples/notes` exits 0 (the sample has no draft); CI runs it |
| The sample's locks migrate | Met | `sherpa lock migrate --root examples/notes`: 38 Android files and 31 iOS files; drift is clean afterwards and every unit is `current`; committed in `06edddf` |
| A version bump and a new guide leave the code hash intact | Met | `test/lock.test.ts`: a patch bump leaves every lock hash of the feature as it was, with no implementer call; a new pack guide makes the 10 model units `revalidate`, then `revalidated` with no model call, and the same body |
| A cold generation calls the model with a full cache | Met, with stand-ins | `test/lock.test.ts`: 10 implementer calls with full caches; the generated tree and the caches are byte for byte the same afterwards |

Tests: 296 pass in 23 files (271 in 19 files before M6a); `npm run typecheck` is clean.

## What was run for real

- **The whole demo, with real Xcode and Gradle**, on a copy of the sample, with a throwaway key: interview, G1, IR writer, G2 and the freeze of the four files, generation by reuse, G3 of the four IR files on both targets, each approval signed, and G4 passes (drift, integrated build, parity, pipeline). It needed two changes to the copy's configuration, not to the repository's; see "Found on the way".
- **`ssh-keygen -Y sign` and `-Y verify`** on this machine, with ed25519 keys made for the tests.
- **`claude -p --output-format json`** (before M6a, in the study): it reports `modelUsage` keyed by model ID, and no top-level model.

## What was not run, and what it costs

- **No real model was called in M6a.** Every model answer came from stand-ins or the recording. Model cost of M6a: $0.
- **The reviser's G0 case has not met a real model.** It passes with a careful stand-in and fails with a careless one, as it should. To measure it, an owner runs `sherpa eval` with the `claude-code` provider. The last full suite cost about $1 to $2 in M5 (see `docs/m5/report.md`), and this case adds one call to the reviser on Opus.
- **G0 on the sample is blocked until an owner acts.** This is by design. The baseline from before M6a counts only once an owner signs `.sherpa/approvers/0001.yaml` and runs `sherpa approvals ratify`. Even then, the new role and prompt change what G0 watches, so a new `sherpa eval --accept` is needed before a real run.

## Deviations from the brief, said plainly

- **The approvers file** is a signed chain under `.sherpa/approvers/`, as agreed on 2026-12-11. The brief asked for `.sherpa/approvers.yaml` and owner-signed commits. Its root of trust is in the person's settings, outside the repository.
- **Revalidation** runs format, rules, lint, build and tests on the bytes the unit already has. It does not run the G3 verifier on the changed checklist entries; a person's G3 run still does that (0045).
- **The reviser** has no locked scenarios to refuse yet (M7) and no Change to stay inside (M8). Its `needs-intent` questions are written to `.sherpa/questions/`, and the person's signed answer to them comes in M6b (0048).
- **The person's answers** (finding uphold/dismiss, question close, decision add) still take a free `--by`, as agreed: they are signed in M6b (0046).
- **The sample's eight G3 approvals** were given on hashes of whole files and no longer match. G4 on the sample reports them open until they are given again, signed, at the end of M6b, as agreed.

## Found on the way

- **The sample's configuration does not match this machine.** `adapters.ios.destination` names "iPhone 17 Pro Max, OS 26.1", and this machine has Xcode 27.2 with "iPhone 18 Pro". `adapters.android.gradle` names Gradle 8.11.1, and this machine has 8.14.5, 9.8.1 and 9.9.2. `scripts/demo.sh` stops at the first iOS generation with "Unable to find a device matching the provided destination specifier", which looks like a code failure and asks the model for a repair. With "iPhone 18 Pro" and Gradle 8.14.5 in the copy, everything passes. I did not change the repository's configuration: which values to commit is your call.
- **The vectors file** carries the version and the hash of its IR, which change on every bump the way a header does. They are left out of its body hash (0045).

## For you

1. **Approvers.** I still need the SSH public keys and roles of the people who approve, as owner, `port-owner:<port>` or `platform-expert:<target>`. With them, an owner signs the first file (`sherpa approvers sign people.yaml`), every machine that approves runs `sherpa approvers trust`, and an owner runs `sherpa approvals ratify`.
2. **The sample's configuration.** Do you want me to commit the simulator and Gradle values that work here?
3. **G0 with real models.** Do you want me to run it (about $1 to $2) once the approvers file exists, so an owner can accept the new baseline?
4. **The push.** The branches are still local. `review/plan` failed with 403 (see `docs/m6/study.md` §3).
5. **Next is M6b**, after your review of this one.
