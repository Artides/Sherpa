# M9 (engineering): study before code

2026-12-12 · stream B of `docs/parallel.md` · plan `docs/review/3-piano-rivisto.md` §3 (D1–D3), §6.1, §M9 · brief `docs/review/6-spec-brief.md` ("D3", "M9") · follows M7 (`docs/m7/report-m7.md`, 0055–0059). Decisions of this stream: 0070–0079.

What this stream builds: the replay job for CI (D1); D3 (`effort`, provider and `promptHash` in G0's fingerprint and in the lock's provenance); G0 by group; the canary; the cold proof's harness (D2); the policy's verdict for G3 in shadow; mutants on `visibleWhen`, `enabledWhen` and the remaining use-case steps, with equivalent mutants; new G0 cases. Not here: any measurement with real models (the integrator runs them, §5), and the suite of 40 seeded IR defects (stream F, blind).

[V] verified in the code; [P] proposed.

## 1. Where each part touches the code

### 1.1 D1, the replay job

- [V] CI (`.github/workflows/ci.yml`) runs `ir check`, `drift` and `ir replay` on the checkout, which is a clean clone of the commit; nothing ever runs `generate` there. `generate` always runs the pack's tools after the units (`implement.ts:342`, `check` at `:183`): format, lint, build, tests. CI runs on Linux, with no Xcode.
- [V] Every input of a unit is in the repository; the unit cache (`.sherpa/cache/`) is per machine and ignored (`.gitignore`). A clean clone can rebuild a template or data unit by program, and a model unit only from its file on disk when its lock entry says it is `current` (`write.ts:115-125`).
- [P] `replayCheck(root)` in `src/core/replay.ts`, exported by `api.ts` as a new function: for each target, plan as `generate` does (`planTarget`), then compute in memory what `materialize` (`write.ts:139`) and the restamp of current model units (`implement.ts:311-316`) would write, and the lock text `writeLock` would write; compare bytes with the disk. A model unit that is not `current` is a call `generate` would make. Plus `ir replay` on every draft. Result: `wouldWrite`, `wouldCall`, `drift`, `replay`; `ok` only when all are empty. No runner is built at all, so the number of calls is zero by construction; a provider that refuses every call is not needed. **Deviation from the plan's wording** ("`generate` on the two targets"): the builds and tests are not run, because they are not part of D1 (same bytes, zero calls) and cannot run on the CI's Linux; the plan's three numbers (0 calls, 0 writes, `drift` clean) are what the check gives.
- [P] `scripts/replay.ts` runs it (the CLI is not this stream's file); the CI gets a job `replay` that clones the checkout again (`git clone --no-local`), so nothing ignored or untracked can help, and runs the script on `examples/notes`.
- Negative tests: a template file changed by one byte → `wouldWrite`; a model unit whose IR input changed → `wouldCall`; the lock rewritten in another order → `wouldWrite` on the lock.

### 1.2 D3, the fingerprint and the lock's provenance

- [V] G0's fingerprint already holds `effort` and the provider, inside the group `models` (`eval/run.ts:67-80`); it holds every prompt in one group `prompts`. `changedSince` (`run.ts:99-103`) is therefore already non-empty when `effort` changes; there is no test of it.
- [V] The runner computes `promptHash` for every call (`runner.ts:158`: system, messages, tools, output schema, `maxTokens`, `effort`) and logs it with the provider; it is the call cache's key with the model and the label (`:172`).
- [V] The lock records `model` for a model unit, nothing else of the process (`write.ts:25-26`, `entryOf` `:91-102`); `implementerKey` (`plan.ts:253-262`) holds the implementer's model, prompts, guide and rules, not `effort` and not the provider, and enters the unit key (`plan.ts:211-216`).
- [P] **A group per role** in the fingerprint, `role:<name>`: the role's model, `effort`, `maxTokens`, provider (the role's or the configuration's), the text of the prompts the role uses (a static table, with a test that every file in `prompts/` belongs to a role), and the G0 cases that measure the role. The seven groups of 0032 stay as they are, so a baseline accepted before keeps its meaning. `runEval` returns the role groups, `acceptEval` signs them into the baseline (`roles:`), `changedSince` adds `role:<name>` for each that differs (only when the baseline has them).
- [P] **The lock's provenance**, optional fields on a model unit's entry: `effort`, `provider`, `promptHash` of the call that wrote the bytes (the first writing, or the last repair call that wrote the unit). Not in the unit key, not in `content`, not in `codeHash` (`g3.ts:186`): what does not change the code does not change its hash. The runner gives `promptHash` and `provider` back with each `CallResult`.
- Negative tests (plan): changing `effort` → `changedSince` holds `role:<that role>` and the role is blocked; a version bump or a guide change with slice and stub unchanged leaves `codeHash` alone (exists since M6a, `lock.test.ts`; kept); changing `effort` leaves every unit `current` and the code hash unchanged, while the lock's provenance of a unit written after says the new effort.

### 1.3 G0 by group

- [V] Today a real run is refused only when a role's model is not the one the baseline measured (`api.ts:93-98`, `acceptedModels`), and the whole command is refused. A changed prompt, rule, pack or `effort` refuses nothing; only P7 notices it, in shadow (`policy.ts:241`).
- [P] `blockedRoles(root)`: role → why. A role is blocked when its group changed; the shared groups block the roles that read them (`schemas`, `profiles`, `rules`: every role; `packs`: implementer, escalation implementer, verifier, which reads the pack's checklist at G3). A baseline without role groups (made before M9) falls back to the global groups: `prompts`, `models` or `cases` changed blocks every role. No baseline: nothing blocked, as today.
- [P] **Where it is enforced.** At the call, in the runner (`runner.ts`, before the cache lookup): a call of a blocked role stops with `g0-blocked`, the groups named. Only for providers the configuration resolves (`providerResolver`, which marks its resolver as real); a provider a test or a recording gives is not bound, as `acceptedModels` is not today. `contextOf` (`api.ts`, shared) is not touched. So `gate run` stops at the first call of a blocked judge and `generate` at the first call of a blocked implementer; a command whose roles are all unblocked runs.
- [P] **P7 by role**: `judgesOf` (`policy.ts:238-258`) compares the judge's own group, not the three global ones. This closes the limit 0057 wrote ("any prompt change makes every judge drift").

### 1.4 The canary

- [P] `evalCanary(session)` (new function in `api.ts`): runs the cases whose labels a program computes and that measure judges (kinds `verifier`, `probe`, `revise`, `scenario`, `skill`, `risk`; a case may set `canary: false` or `true`), compares each case with the same case in the accepted baseline (its floors and the tolerances of `TOLERANCE` by metric), never accepts, and writes `.sherpa/evals/canary/<date>.yaml`. A role whose case regressed is `drifted` in P7 until the next accepted baseline (shadow). Scheduling is the owner's machine (`claude-code` uses the subscription; CI has no credentials): `scripts/canary.ts`, weekly.
- Negative test: a canary whose probe case falls under its floor → P7 fails for the probe and names the canary; a canary that passes changes nothing.

### 1.5 D2, the cold proof's harness

- [V] `generate --cold` exists (`api.ts:413`, M6a): a copy, no unit or call cache, every model unit of the target (or of one IR) written again; nothing in the tree changes.
- [V] The run log does not say which unit a repair wrote: the repair loop logs `tool` events by name only (`runner.ts`, `loop`), and `generate` events count repairs per IR (`api.ts:430-445`).
- [P] From now the repair loop logs `repair-write` with the unit (`implement.ts`, `write_unit`). `coldUnits(root, target)`: per kind, a state machine (`machine`, else `screenModel`), a use case that calls a port (`useCase` whose slice has a `call` step), a view (`screenView`): the unit with most `repair-write` events in the run logs, else the longest slice; the rule is in the code and its output in the report.
- [P] `coldProof(session, target, {k = 5, units?})` (new function in `api.ts`): for each unit, K times: a fresh copy, only that unit written cold (`Implementer` takes the set of units to rewrite; the others stay as they are), the IR's checks, the repair loop as usual. Per run: first pass, done after repairs, cost, calls. Criterion ≥ 12/15 first pass, 15/15 done (scaled: ≥ 80% and 100%). Report `.sherpa/reports/cold-proof-<target>.yaml` with the rate per unit. Nothing in the project changes but the run log.

### 1.6 The policy's verdict for G3, in shadow (D-12)

- [V] `runG3` (`g3.ts:84-279`) records nothing of a policy; its human layer passes on an approval found for the code hash (`:276`).
- [P] `g3Verdict` in `policy.ts`, same form as 0057 (each condition `holds`, `fails` or `unmeasured`, with evidence), from D-12 (b): **Q1** layer 1 clean (files current, oracles, trace, build and tests); **Q2** no blocking finding of the verifier open, and no risk finding; **Q3** not an exception: not high risk, not a port (a module people own), no hand code (M12; today: nothing to check, said so); **Q4** no repair: every model unit of the IR passed on its first writing in the last `generate` (`reports/generate-<target>.yaml`); **Q5** no region changed outside the changed element (`outside`, same report); **Q6** the G3 verifier is measured: a G0 case of kind `skill` over its floor in the accepted baseline, its group unchanged (as P7); **Q7** the IR's G2 verdict did not refuse; **Q8** no budget or attempt ran out. Written when G3 reaches its human layer with an approval, to `.sherpa/policy/g3/<ir>@<target>-<code12>.yaml`, `shadow: true`, beside the approval; it decides nothing. `policyShow` reads only G2's (shared file); a new function `policyShowG3`.
- Nine negative tests, as for P1–P8: one per condition, and one with Q6 `unmeasured` (no `skill` case) and Q4 failing together.

### 1.7 Mutants

- [V] `mutantsOf` (`interpreter/mutate.ts:29-70`): transitions, guards, assignments, effects, boolean derived values, `check` steps. Records observe visible nodes (`run.ts:424-451`) but not whether a node is enabled; nothing in the interpreter reads `enabledWhen`.
- [P] New mutants: `negateVisible`, `dropVisible` per node with `visibleWhen`; `negateEnabled` per node with `enabledWhen`; `swapError` on a use-case step's error (`check.else`, `apply.else`, a `call.errors` value) when the use case has another error. **`enabledWhen` mutants are reported as unobservable** and left out of the score (question 3): no record shows them, so they would only lower every score.
- [P] **Equivalent mutants.** `.sherpa/mutants/<ir>.yaml` lists mutants declared equivalent, each with a reason and who declared it. A program looks for a counterexample on the feature's 30 walks (0050) plus the written scenarios: a walk whose records differ on the mutated IR. Found → the mutant stays in the score as a survivor, with the walk named. Not found → left out of the score, and the behavior packet says it in a sentence ("We hold that … changes nothing: <reason>"). The declaration is data, not IR: it is not in the IR hash, and a changed IR makes a declaration whose mutant no longer exists void.
- Negative test (plan): a mutant declared equivalent for which the walks give a counterexample stays in the score.
- Effect on the sample: the score of `notes.feature` changes (59 mutants today); the tests that pin 59/53 are updated with the new numbers; if the sample falls under 0.8 the study's stop applies (§4).

### 1.8 New G0 cases

- [V] Kinds today: `generate`, `verifier`, `probe`, `revise`, `scenario` (`run.ts:162-272`). The engine of the cases is built inside `evalRun` (`api.ts:561-608`, shared); its `inspect` calls `inspectG2(ctx, artifact, layer)` (`g2.ts:457`).
- [P] New kinds run through `inspect`, so `evalRun` is not touched: `inspectG2` hands the kinds it does not own to `src/core/eval/kinds.ts`. Each returns findings `{id, severity}` scored by labels, as `verifier` and `probe` are, plus metrics of its own:
  - `skill` (G3 verifier), case `notes-verify-skill-seeded`: one generated file of the sample with a seeded breach of one checklist statement (a view without the node's accessibility identifier); the verifier reads it against the pack's checklist; labels on `g3.skill:<item>:<path>`. Haiku, cheap.
  - `risk` (high-risk reviewer), case `notes-risk-seeded`: a defect across two files (the port maps an error the feature's use case no longer maps), reviewed as G2 reviews a high-risk file with what it requires; labels on `g2.risk:*`. Fable. For D-16.
  - `write` (IR writer), case `notes-write-golden`: the writer writes the sample's four files from the approved brief, one kind at a time (0056); program labels: every file loads and passes layer 1 (`loads`), and the share of the golden scenarios that run on the written feature (`golden`, reported, no floor: IDs may differ).
  - `repair` (escalation implementer), case `notes-repair-seeded`: one model unit of the generated sample broken by a seeded edit, accepted by its lock, checked; the escalation implementer repairs it directly; labels: the check passes after, only the seeded unit was written. Needs the target's tools: run by the integrator with the real tools; in tests the build stand-in fails once.
- A role whose judging kind has no case is `unmeasured`: **its findings do not block** (plan's negative test). Today the high-risk reviewer and the G3 verifier have no case, so their findings block unmeasured; once `skill` and `risk` exist no judge is in that state, and the test takes the cases away with a module mock, not with a switch in the engine.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M9 changes |
|---|---|---|
| 0032 G0 | Seven groups; a real run refuses only a model the baseline did not measure | A group per role besides the seven; a call of a role whose group changed is refused (`g0-blocked`), whatever the model |
| 0057 policy | P7 drifts every judge on any change of prompts, models or cases | P7 reads the judge's own group, and the last canary |
| 0045 lock | `model` is the only provenance of a unit | Also `effort`, `provider`, `promptHash`; none enters a hash |
| 0026 mutation | Mutants of transitions, guards, assignments, effects, derived values, `check` steps; equivalent mutants count against the score | Also `visibleWhen`, errors of steps; `enabledWhen` listed as unobservable; equivalent mutants declared and checked by program |
| 0022/0029 G3 | A person approves every IR × target | Unchanged; a policy verdict is recorded beside it, in shadow |
| 0043 CI | Checks on the checkout | A replay job on a second, clean clone |
| 0049 model ID | The returned ID is checked | Unchanged; the canary covers a change under the same ID |

## 3. Questions whose answers change the work

1. **G0 blocks real runs now.** The sample's accepted baseline (2026-12-11) predates M7's prompts; with blocking by group, every real call on the sample is refused until an owner accepts a new baseline, and real keys are a final follow-up. [Recommended] Block, as the plan says; the integrator runs G0 on a copy and accepts it with the simulated key (as in E0), and the sample's own baseline is renewed with real keys. Alternative: a warning only until real keys exist. Changes: one line in the runner (stop or log).
2. **What shared groups block.** [Recommended] `schemas`, `profiles`, `rules` block every role; `packs` the implementer, the escalation implementer and the verifier. Alternative: `rules` split by `scope` (spec rules block the spec roles, code rules the code roles); finer, and the rules file is small. Changes: a table.
3. **`enabledWhen` mutants.** No record shows whether a node is enabled. [Recommended] List them as unobservable, out of the score, until M14's view tests observe it. Alternative: add `enabled` to the records now: oracle version 1.1.0, every stored oracle rewritten (`vectors write`, `walks write`), the sample's G3 approved again. Changes: the interpreter and the sample.
4. **Who declares an equivalent mutant.** The plan: an AI proposal with a reason. A new role needs a prompt and a G0 case. [Recommended] In M9 the declaration is a file a person (or a later role) writes, checked by program; the AI proposal comes with M13's Change, which is where survivors are met. Changes: a role, a prompt, a case.
5. **What a failing canary does.** [Recommended] P7 fails for the roles whose cases regressed, the report says so, nothing is blocked: a change under the same ID cannot be undone by us, and blocking would stop all work. Alternative: block those roles as G0 by group does. Changes: one condition.
6. **The conditions of the G3 verdict** (§1.6, Q1–Q8, from D-12 (b)). [Recommended] As listed. Changes: the conditions.
7. **The judge chain's harness.** M9's deciding measure (three readings of 40 seeded and 20 sound IR files, the 16 sound variants made by program) is not in this stream's list, and the seeded suite is stream F's. [Recommended] Stream B builds the harness and the generator of sound variants after the listed parts, reading F's suite from a folder whose format F and B agree on (one IR file per case, a `case.yaml` with the expected finding by element; nothing of F's content seen by B). Changes: who builds it and when.
8. **The escalation implementer's case needs the targets' tools.** [Recommended] Defined and tested with the build stand-in here; run by the integrator with Xcode and Gradle, a few machine minutes. Alternative: leave it out of the suite until M12. Changes: whether `eval` needs the tools for that case.

## 4. Stops

- The extended mutants put the sample's feature under `limits.mutationScore` (0.8): G2 would fail on the sample. Then the new mutants enter the report but not the score until the owner decides (new scenarios are a spec change, with models).
- A change here makes the sample's generated files drift: reported, not regenerated with builds.

## 5. The measurements the integrator runs (real models, one at a time)

Prices of the sample's config; costs from M7's measures where they exist (`report-m7.md` §3). Cap of M9: $60 (plan, stop); estimate $32–58.

| # | What | Command | Models | Calls | Estimate |
|---|---|---|---|---|---|
| 1 | G0 suite on a copy with the new cases, twice if the first fails on a fault of a case; accept with the simulated key | `sherpa eval` then `sherpa eval --accept` | Haiku, Opus, Sonnet, Fable | ~60 (generate ~20, judges ~30, write 4–8, risk 1, repair 2–4) | $3–5 a run; $6–10 |
| 2 | Cold proof, iOS, K=5 on the three units the rule picks | `coldProof` (wanted command `sherpa generate --cold --proof`) | Haiku; Sonnet on escalation | 15 + repairs | $0.5–2; +$2 if the stop asks for Sonnet on the same 15 |
| 3 | Canary, first run, to see its cost and noise | `evalCanary` (wanted `sherpa eval --canary`) | Haiku, Opus | ~10 | $0.5–1 |
| 4 | Judge chain, three readings on F's 40 seeded and 20 sound files (after question 7) | harness | Haiku (verifier, probe), Fable on high-risk files | 60 × 3 chains (~10–20 calls each) | $6–12 at M7's measured G2 cost; the plan's $18–27 is the ceiling |
| 5 | Tuning of prompts on F's 25 tuning cases, two passes | harness | as 4 | 50 chains | $3–8 |
| 6 | The judge scale (6.1) if a judge misses its threshold | `eval` on that case at higher effort, then the next tier | Haiku medium, Sonnet | per case | up to $5 |
| | **Total** | | | | **$19–39** against the $60 cap |

Order: 1 (its baseline is what lets 2–5 run under G0 by group), then 2, 3, then 4–6 when F's suite exists. Each run on a copy (`scripts/e0.sh prepare` makes one), `--run <id>` so costs add up per measure.

## 6. Order of work

1. Tests first for the plan's negative tests: `effort` → `changedSince` and the group blocked; a changed group → P7 refuses; a role without a case → no blocking finding; an equivalent mutant with a counterexample stays in the score.
2. D3 and G0 by group (fingerprint by role, baseline, runner, P7, lock provenance).
3. The replay check, its script and the CI job.
4. Mutants and equivalent mutants.
5. The G3 verdict.
6. The new G0 cases (`skill`, `risk`, `write`, `repair`) and the stand-in's answers.
7. The canary; the cold proof's harness.
8. Decisions 0070–0079; the full suite once.
