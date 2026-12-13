# M13: study before code

2026-12-13 · stream `s/m13-change` of `docs/parallel.md` · plan `docs/review/3-piano-rivisto.md` §2.2 (R5, R6, R7, R8), §2.4, §4.3, §5.1, §6.2, §M13 · brief `docs/review/6-spec-brief.md` ("Two decisions per Change", "Verify", M13) · follows M8 (0060–0064, `docs/m8/study-m8.md`) and M12 (0090, `docs/m12/study-m12.md`) as they are on integration (cac69eb). Decisions of this stream: 0110–0119.

What this stream builds: the Change object (Code and Spec modes, its base, branch and worktree, `behind`); the two decisions (R8), with the Result decision covering the freeze, the regenerations, G3 per target and the fate of the hand code; the loop of 2.4 as one product, the token and platform-only outcomes, Verify, cancellation and progress, the budget per Change, and the three cost numbers per Change in `metrics`. Not here: the CLI, the RPC methods and the README rows (M15 owns `src/cli/main.ts`, `src/server/rpc.ts` and `README.md`; the report lists what is wanted), any measurement with real models, the packs and M16's schemas.

[V] verified in the code; [P] proposed.

## 1. Where each part touches the code

### 1.1 The Change object

- [V] M8's record `.sherpa/changes/<CH-n>.yaml` (`backport/change.ts` `ChangeRecord`) holds the target, the IR, the diff, the reads, the questions, the intent, the rounds and the outcome; its status ends at `ready`, `neutral`, `exception` or `closed` (`backport/loop.ts`). Nothing after the loop: no freeze, generation, G3 or G4 belongs to it. It knows no base and no branch.
- [P] The record grows, with optional fields only (an M8 record reads as a Code Change): `mode` (`code` | `spec`), `base` (the frozen IRs it started from, by `id@version` and hash, and, in a git repository, the branch and commit it started from), `branch` and `worktree`, `route` (the rung taken: `token`, `platform-only`, `backport`, `neutral`), `ladder` (each rung tried, with its outcome), `token`, `verify`, `result`, `shown` (when each packet was shown, for human minutes) and `voided`. New statuses: `token` (a token edit found, waiting for Result), `behind`, `done` (G4 passed and the Change declared ready).
- [P] `src/core/change/` holds what M13 adds; the loop's steps stay in `backport/` and are called, not copied.
- [P] **Code mode** (`changeStart`, mode `code`): opens M8's record from the diff, records the base, tries the token rung by program (1.4); a token edit goes straight to Result; anything else goes through M8's loop (read, answers, intent, scenarios, Behavior, revise, check, divergences).
- [P] **Spec mode** (`changeStart`, mode `spec`): a Change on a frozen feature with no diff and no reader. Intent, scenarios with C1, Behavior, revise as in Code mode; the checks on code are replaced by Verify (1.6): there is no hand code, the code is regenerated from the frozen draft inside Result.
- [P] **Branch and worktree.** In a git repository, `branch: true` makes a branch `change/<CH-n>` from the current commit and records `base.branch` (the branch it came from) and `base.commit`; `worktree: <path>` makes it with `git worktree add` and opens the Change inside the worktree, whose root every later step takes. Out of git: in place, and the base is the frozen IRs alone.
- [P] **Behind.** Before every step and at `ready`: the base is the frozen IRs (every `id@version` but the versions this Change froze) and, with git, the head of `base.branch`. A difference makes the Change `behind`: its signed decisions are moved to `voided` (they no longer count), and every step but `changeRebase` refuses. `changeRebase` records the new base and sends the Change back to the first decision it lost (Behavior → `scenarios`; Result → the status Result was asked from).

### 1.2 The two decisions (R8)

- [V] Behavior is M8's `signBehavior` (signed, locks the new scenarios). After the loop, a person approves G2 with `gate approve` (a decision), and then G3 once per IR and target (`approve G3`, 4 IRs × 2 targets in the sample) before G4 passes (`g4.ts` layer 4): today a backport costs one Behavior and up to nine more signatures.
- [P] **Result** is one packet and one signature. `changeResultPacket(session, id)` stages, in a throwaway copy of the project, everything the Change would do after its loop: the draft frozen with no approval (as the checks on code stage it, 0063), the policy's verdict computed on it (shadow, shown after the audit), the two targets generated (the hand code first absorbed, kept or set aside: 1.5), G3 run on every IR whose code changed to its human layer, and G4's layers 1–3. The packet says, in words checked by `packet/language`: the intent, the audit (the behavioral diff of the draft, the scenarios new and changed), then the policy's verdict, what was regenerated on each target, the G3 of each IR and target with its code hash, what becomes of the hand code, G4's three layers, the cost so far. Its hash is over a structured object that names the G2 packet hash and artifact hash, every G3 packet hash and code hash, and the outcome. Refused when the Change is not out of its loop (`ready`, `neutral` or `token`), when G4's layers 1–3 fail in the copy, or when the change is behind.
- [P] `changeResult(session, id, hash, key)`: stages again (the copy now finds every unit and call in the caches brought back from the first staging: no model is called twice) and refuses on another hash; signs the hash once (`signAnswer`, `owner` or `platform-expert:<target>` of the edited target, R7) into the Change; then, in place, records the G2 approval and freezes, absorbs or adopts the hand code, generates the targets, and records each G3 approval with the same key, checking that each packet hash is the one signed. Each approval is an ordinary signed record (0046), so gates, drift and G4 read them as today; the Change lists their IDs under `result.approvals`. A gate whose packet differs from the one signed stops the step and voids the Result.
- [P] **Counting** (`changeCount`): decisions are the signed records of the Change that hold: one Behavior per round, the Result, an exception decided; interactions are the answers to the reader's questions, to divergences, and to the reviser's questions on the IR since the Change opened, and every intent after the first (the first is part of Behavior). The normal path: two decisions, at most eight interactions (R8).
- [P] `changeReady(session, id)`: runs G4 on every composition that holds the Change's IR; refused when one does not pass, when a decision does not hold (signature, role) or is voided, when the Change is behind, or when there are more than two decisions on the normal path. Then `done`.

### 1.3 The ladder in the Change (5.1)

- [V] M12's `handClimb` (`api.ts`) tries token, platform-only, backport, seed, unit; token and backport are probes the caller gives; the outcome is in `.sherpa/units/ladder.jsonl`.
- [P] The Change fills the probes: token by program (1.4), platform-only from the Result (1.5), backport from M8's loop (`ready`). The rungs tried are recorded in the Change (`ladder`) as in M12's file.

### 1.4 The token outcome (5.1 rung 1)

- [V] The motion tokens of the sample live in `.sherpa/tokens/motion.tokens.json`, an input of the `motion` profile; the packs turn each transition into a constant through a template unit (`motion.tokens`, `MotionTokens.swift.tpl`, `MotionTokens.kt.tpl`), from `tokensOf` (`generate/view.ts`). The IR names the profile, not the file's hash.
- [P] `tokenEdit(ws, target, diff)`: when every file of the diff is a template unit that renders tokens, each edited line is matched against the lines of the template's `{{#each motion.transitions}}` block turned into a pattern; the values read give the new token (`duration`, `delay`, `timingFunction`). It is a token edit only when the template, rendered with the new token file, gives exactly the edited bytes (body without the header). Then the Change is `token`: the token file's change is recorded (token, before, after), the file is written in place, and Result regenerates both targets (template units: no model) and approves G3. No Behavior: the vectors do not change (R8, "a patch with identical vectors asks for no signature" but the G3 approvals, which are the Result).

### 1.5 The fate of the hand code, and platform-only

- [V] An edited model file is `edited` until something accepts it; `materialize` leaves it alone and drift fails (`write.ts:166-199`).
- [P] **Backport (absorbed, the default).** In Result, for each edited model file: when its unit is stale under the new IR, the lock takes the person's bytes as the file's previous content, so `generate` writes the unit again in minimal-diff from them (0020, 5.1: the person's code reaches the implementer only as the previous file); when the unit is not stale, the engine's bytes are put back (the other units carry the behavior). **Seed** on request: M12's adoption (`hand adopt --rung seed`) after the regeneration of the other target.
- [P] **Platform-only** (the person says so in Result, with a reason): only from a Change whose frozen IR holds on the edited code (`neutral`). The file is adopted as an M12 unit with reason `neutral` (or `platform-quirk`), signed in the same command; the IR is not touched; the other target is not regenerated; G3 of the IR on the edited target is in the Result. With no key, a key that is not listed, or a role that may not sign: refused. Neutral hooks (M14) are where such code belongs once declared in the IR; a declared hook body is out of this rung (that is an IR change).
- [P] **Neutral and discarded.** A `neutral` Change with no platform-only declaration puts the engine's bytes back: the person's refactor is not kept.

### 1.6 Verify

- [V] G2 runs deterministic layers then judges; the judges block only on findings whose evidence a program checked (0012). The brief: "The AI static check an author asks for is advisory. It blocks only with evidence a program can check again."
- [P] `changeVerify(session, id)`: deterministic and blocking: G2 layer 1 on the draft (schema, CEL, provenance, `scenario/locked`), the draft's own scenarios in the interpreter, the replay of its operations, C1. AI and advisory: G2's verifier and probe on the draft, their findings listed in the Change with `verified` saying whether a program checked the evidence; none stops Verify. Result asks for a Verify that passed on the draft as it is (by hash). In Spec mode, Verify is what makes the Change `ready`.

### 1.7 Cancellation, progress, budget

- [V] The RPC server has no cancellation; long steps (checks on code, generation, G3, G4) take minutes on real tools. `budgets.change` is read by M8 before each model step (`changeBudget`, soft and hard), not high risk.
- [P] `ChangeSession` = `Session` and an optional `signal` (an `AbortSignal`) and `onProgress`. Every M13 step checks the signal between its parts (each target, each IR, each gate) and passes it to the tools it runs (an `Exec` that kills its child on abort); a model call in progress finishes. A cancelled step leaves the Change at the last step done (`ChangeCancelled`). Progress is an event `{event: "progress", change, step, done, of, what}` through `onEvent` and `onProgress`; the integrator maps it to an RPC event and `rpc.cancel` to the signal.
- [P] The caps apply to every model step of a Change, the staging of Result included, and `softHighRisk`/`hardHighRisk` replace `soft`/`hard` when the Change's IR is high risk.

### 1.8 Three numbers per Change

- [P] `changeCost(root, id)` and `metrics(root, CH-n)`: dollars (the Change's run log), machine minutes (`durationMs` of its gates, generations and checks), and people: decisions, interactions, and human minutes, each interaction or decision counted from when it was shown or asked to its signed answer, capped at 15 minutes each: an upper estimate, said so. `metricsOf(root, run)` gains `change` when the run is a Change.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M13 changes |
|---|---|---|
| 0015/0046 approvals | One signature per gate approval | Unchanged records; a Result records several of them with one signature of the person over one packet that names them all |
| 0029 G4 | Layer 4 waits for every G3 approval | Unchanged; a Change gives them through Result |
| 0062 change record | Ends at `ready` | Continues: Verify, Result, `done`; `behind` |
| 0090 ladder | Token and backport are the caller's | The Change is that caller |
| 0016 freeze | G2 passed and approved | Inside a Change, freeze is a part of Result |

## 3. Questions whose answers change the work

1. **One signature for Result.** [Recommended] The person signs one packet that names every G2 and G3 packet hash; the engine records those approvals with the same key in the same command, and the Change lists them. Alternative: every approval signed apart (up to nine signatures for the sample). Changes: `changeResult`.
2. **How Result is shown before freeze.** [Recommended] Staged in a throwaway copy, caches and run log brought back, applied in place after the signature, checked hash by hash. Alternative: G2 approved first (a third decision). Changes: the staging.
3. **The hand code of a backport.** [Recommended] Absorbed: the edited target is regenerated with the person's bytes as the previous file. Alternative: always a seed (M12). Changes: one default.
4. **What counts as a token edit.** [Recommended] Only an edit that the token template, rendered with new token values, gives byte for byte. Changes: the matcher.
5. **Platform-only.** [Recommended] An M12 unit with reason `neutral` (or `platform-quirk`), only on a `neutral` Change, signed in Result. Changes: where the code goes.
6. **The base.** [Recommended] The frozen IRs always, and the base branch's head in git; behind voids the decisions; rebase sends the Change back to the first lost decision. Changes: what moves a Change behind.
7. **Spec mode.** [Recommended] The loop without the reader and the checks on code; Verify makes it ready. Changes: one route.
8. **Verify.** [Recommended] As §1.6. Changes: which checks block.
9. **Human minutes.** [Recommended] Shown → answered, capped at 15 minutes each. Alternative: only what the integrator writes in `measures.yaml`. Changes: one number.
10. **Cancellation.** [Recommended] Between parts and in tool runs; a model call finishes. Changes: where the signal is read.
11. **The name of the last state.** M8 calls the loop's exit `ready`. [Recommended] `changeReady` (the plan's "`ready`") ends at status `done`. Changes: a word.

None is blocking: I go on with every recommendation.

## 4. Stops

- The staging copy cannot give the same bytes as the in-place application (a cache miss calls a model again): then Result applies in place only and the packet's G3 part is shown after the freeze, a third decision, and the report says so.
- The plan's M13 stop: a median over 10 human minutes, over two signatures or over eight interactions per Change on the sample.

## 5. What the integrator's measurement run needs

- On a copy (`scripts/e1.sh prepare`), `scripts/change.ts` end to end with real models on one code-driven Change of the sample, one token Change and one platform-only Change: about $1–2.5 for the backport (M7 and M8 measures), $0.1–0.3 for the token Change (G3's verifier only), $0.05–0.2 for platform-only; with the real tools, 20–40 machine minutes. The plan's $10–18 for M13 holds the repetitions.
- The three numbers of each Change (`metrics --run CH-n`) for the stop of §M13.

## 6. Order of work

1. Tests first for M13's negative tests: a backport before its checks is refused; C2 failed blocks; `ready` with G4 failed is refused; a base that moved makes the Change `behind` and voids its approvals; a platform-only outcome with no signature is refused.
2. The record, the base, branch and worktree, `behind` and rebase.
3. Token; Verify; the Result packet, its staging and its application; platform-only; `ready`.
4. Cancellation, progress, budget; the three numbers.
5. `scripts/change.ts` and its test (code, token, platform-only to G4 on both targets); decisions 0110–0114; the full suite.
