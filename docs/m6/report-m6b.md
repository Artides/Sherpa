# M6b: stop report

2026-12-12 · branch `m6b`, commits `e619890`, `8796155` (study and answers), `4938a8d`, `2a3404e`, `728307e`, `2caf5d2`, `e9fcad4`, `9dfd8f3`, plus this report (local, not pushed) · brief: `docs/review/6-spec-brief.md`, plan `docs/review/3-piano-rivisto.md` §M6b · study and answers: `docs/m6/study-m6b.md`

## What was built

| Part | Where | Decision |
| --- | --- | --- |
| Random walks beside the vectors, the oracle version, `oracle/edited` and `oracle/version` at G3 and G4, `trace/walk`, `vectors write` / `walks write`, the walks' self-test | `src/core/interpreter/{walks,oracle}.ts`, `src/core/gates/{g3,g4,freeze}.ts`, `src/core/generate/plan.ts` | 0050 |
| The behavior packet in words, its exception part, `packet/language`, G2's human layer on it; a frozen file keeps the approval of its freeze | `src/core/packets/{words,behavior,lint}.ts`, `src/core/gates/g2.ts` | 0051 |
| Signed answers (`sherpa-answer`, `--by` refused), conventions from signed answers only, the log's `spec` and `code` sides | `src/core/answers.ts`, `src/core/spec/conventions.ts`, `src/core/spec/decisions.ts` | 0052 |
| Questions with due dates, waiting (exit 3) and parking on the subject, delegation, `inbox list` / `notify` / `reopen` | `src/core/questions.ts` | 0053 |
| Durations, lead time, decisions and interactions in `metrics`; triage before repair; `roles.<role>.timeoutMs` | `src/core/metrics.ts`, `src/core/generate/implement.ts`, `src/core/model/runner.ts` | 0054 |
| The readability test: ten packets, shuffled, the key sealed by its hash | `docs/m6/readability/` | — |

Every command is in the CLI, the JSON-RPC server and the README (the docs test checks that).

## The hypothesis that could stop M6b

It held. The templates took the walks unchanged (no template text, pack or model-unit key changed); 30 walks per feature cost Android 1.42 s → 1.41 s and iOS 2.60 s → 2.78 s for the whole check (the tests alone about 3× on iOS, 0.05 → 0.15 s). The walks catch 53 of 59 mutants (89.8%, threshold 80%). Details in 0050.

## Checks

Tests: 332 pass in 27 files (296 in 23 files at the end of M6a); typecheck clean. `sherpa ir check` and `ir replay` on the sample are clean. The packets of the sample's six frozen versions pass the lint with every condition in words.

One test (`eval.test.ts`, "a person accepts a passing result…") takes about 26 s alone and went past the 60 s limit once under the whole suite; it has 180 s now. It is load, not a defect, and it happened before M6b's changes too.

## What was run for real, and what it cost

- **Xcode and Gradle**, on copies of the sample with this machine's values (iPhone 18 Pro, Gradle 8.14.5): the timings and the regeneration of the generated trees for the walks; 42 tests pass on both targets.
- **A defect-seeding agent** (a Claude Code subagent, no API cost) wrote the five defective copies of the readability test without seeing the renderer.
- **An incident: real model calls.** In step 1, my first regeneration copy kept the repository's simulator and Gradle values. The checks failed for reasons of the environment, and the repair loop called Haiku and Sonnet through claude-code: about **$0.094** at API prices, on the subscription. Nothing went into the repository. From then on every run on a copy used `SHERPA_RECORDING` with no answers, so any model call fails instead. The triage of step 5 would not have stopped this case: a destination or toolchain error names no file. Telling an environment failure apart is for M7 (the adapter's environment check).

No other model was called. Model cost of M6b: about $0.094.

## Deviations, said plainly

- **The walks' seed** comes from the IR hash without `version`, `frozen` and `status`: a patch bump must not change the code. The plan said "the IR hash" (0050).
- **The sample's stored oracles were stale** before M6b (frozen before `ac3faae` changed the candidate values). `vectors write` rewrote them, as the new `oracle/edited` check requires (0050).
- **Waiting and parking** apply to the subject until the Change exists (your answer 2). A brief's own questions keep their gate as the rule and never take a default by time; only the reviser's questions make an IR wait (0053).
- **Conventions are not yet checked by a gate**: `conventionProblems` exists and is tested. G2 will report it once the inbox shows conventions.
- **The inbox lists questions only.** Escalated findings and gates that wait for a person join it with the Change (M13).
- **Interactions per run are not counted**: answers happen outside a run.
- **The readability test has five defective packets, all on the feature.** The agent found the app composition too thin to carry a behavior defect a product person could notice. Five sound packets cover the domain, the port, the feature twice and the app.

## Found on the way

- **The sample's question `Q-1`** (the product owner's, closes at G4) was born at the sample's G1 approval. It is due 2026-12-15 and **parks the sample on 2026-12-24** unless it is answered (`sherpa question close notes Q-1 --key …`) or reopened. That is the new rule working; you decide how to close it.
- **G3 of the sample cannot be given again without models.** Its verifier and the port's risk review call models, and the call cache is not in the repository. In a copy (this machine's values, no model) G3 of `notes.app` reaches the human layer on both targets; G3 of the domain, the port and the feature stops at the first model call. Re-approving them means G0 accepted with a real key, then G3 run with real models on both targets.

## For you

1. **The readability test** (one to two hours): `docs/m6/readability/README.md`. Fill `answers.md` and commit it; then I open the key (outside the repository, in `.review-context/`, its hash in the README) and write the result here.
2. **Approvers and keys.** Still needed, as after M6a: the keys and roles, `approvers sign`, `approvers trust`, `approvals ratify`.
3. **Real models.** With the approvers in place: `sherpa eval --accept` for the G0 baseline (about $1 to $2 in M5), then G3 on the sample's three IR files on both targets (verifier and the port's risk review). Do you want me to run them, and with which budget?
4. **`Q-1` of the sample**: answer it, or let it park on 2026-12-24.
5. **The push.** Branches `m6a` and `m6b` are still local (403 on the remote).
