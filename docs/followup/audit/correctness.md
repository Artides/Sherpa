# sherpa: correctness of the flows and the state machine

Audit of `develop` @ e4fdcfd (snapshot `/home/claude/sherpa`, read-only). Scope: flow A and flow B over `.sherpa/changes/CH-n.yaml`, phases, resumability, rebase, stale writes, the RPC write queue, partial failure, signing and roles, lock states, and concurrency.

**Method.** I read the code paths end to end. Then I wrote failing tests in a copy (`/home/claude/work-correctness`), built on the harness of `test/change.test.ts` (scripted provider, fake Xcode/Gradle, throwaway keys). No real model was called and nothing was pushed.

**Tests written.** All are in `/home/claude/work-correctness/test/audit/correctness.test.ts`. Run them with `npx vitest run test/audit/correctness.test.ts`, about 3–5 min. You need `ssh-keygen`: I installed `openssh-client`, because the container lacked it.

Each test asserts the behaviour the engine **should** have, so every test fails today. Each one prints a `[C-n]` line with the observed state.

| Test | Finding | Result today |
|---|---|---|
| C-1a | F1, token Result signed by the iOS platform expert | FAILS: signed record left behind, Android code rewritten, iOS G3 approval recorded, then a role error |
| C-1b | F1, backport Result signed by the iOS platform expert | FAILS: signed record left behind, then a G2 role error |
| C-2a | F2, `generate` during an open in-place flow B | FAILS: the person's edit is overwritten from the cache |
| C-2b | F2, a `discarded` Result | FAILS: an unrelated edited file on the same target is reverted |
| C-3 | F3 (already a skipped test upstream) | FAILS: `waiting: null`, and every `flow.next` throws |
| C-4 | F4, exception `freeze` on code with no draft | FAILS: the packet says "absorbed", and the edit is silently reverted |
| C-5 | F5, worktree flow | FAILS: behind at once ("notes.domain@0.1.1 is gone"); the same `CH-1` is handed out again in the main tree |
| C-7 | F7 and the flow facade | FAILS: a stale staged packet deadlocks the flow (approve refused, `flow.next` runs nothing) |
| C-8 | Rebase after an applied Result | FAILS: dead end at `behavior → revise` ("no draft … frozen"); the frozen IR's G2 approval sits in `voided/` |
| C-9 | `flow.status` (a "read") during a signed Result | FAILS: the flow goes behind its own freezes, and the signed Behavior is deleted from the record |
| C-10 | One IR, one open flow | FAILS: a second flow opens on the draft of a flow waiting for its Result |

The test IDs are not the finding IDs. Map from test to finding:
- C-1a and C-1b → C-1
- C-2a and C-2b → C-2
- C-8 → C-3
- C-9 → C-4
- C-7 → C-5
- C-4 → C-6
- C-10 → C-7
- C-5 → C-8
- C-3 → C-9

The last full run confirmed all 11 failures (11 failed of 11).

Baseline: `test/change.test.ts` passes, except 2 tests that time out at 60 s on this slow container. That is the environment, not the code.

---

## Findings, ranked

### C-1 (F1 confirmed). The Result is signed before anyone checks that the signer may give the approvals it carries. A Result can then fail after the signature, after it has already written code and approvals.
- **Severity:** high. **Confidence:** VERIFIED-BY-TEST (C-1a, C-1b).
- **Evidence.**
  - `src/core/change/result.ts:400`: `signResult` signs with `changeRoles(target)`, which is `owner | platform-expert:<target>`.
  - `result.ts:404` saves the signed `ResultRecord` with `applied: false`. Then `carry` runs.
  - `freezeStep` calls `approve` → `recordApproval`, which needs `approvalRolesFor` (`approvers.ts:138-154`):
    - G2: an owner. For a **port**, only `port-owner:<port>`, which not even an owner has unless also listed as port owner.
    - G3: an owner or `platform-expert:<that target>`.
  - Nothing checks these roles before signing. The test signers (`sample-developer`, `simulated-owner`) hold every role, which hides the problem.
- **What happens (C-1a, token route, iOS expert).**
  ```
  error: iOS Expert has none of the roles that may approve G3 on notes.feature@android
  result record: {"by":"ios-expert","applied":false,"approvals":["G3-notes.feature@ios-3087e1bc58e9"]}
  android Kotlin changed: true; approvals added: 1
  ```
  The token file was written. Both targets were regenerated in the project. The iOS G3 was approved. Then the Result stopped. That is a half-applied Result, under a signature from someone who could never apply it.
- **C-1b (backport).** It fails at the very first G2, right after signing. The iOS expert was allowed to give the intent and sign Behavior (`changeRoles`), so the flow leads a platform expert into a dead end.
- **By reading (port).** For flow A, `target` is `""`, so only an owner signs. If the flow's `irs` contain a port (the sample has `notes.note-store`), an owner without `port-owner:notes.note-store` freezes the domain and then fails at the port. Same pattern, partial.
- **Fix (smallest).** After `staged()` in `signResult`, and before `signAnswer`, compute the roles every approval needs:
  - for each `shown.g2` entry: `approvalRolesFor("G2", artifact, port?)`;
  - for each `shown.g3` entry: `approvalRolesFor("G3", …)`.

  Refuse unless `personOfKey(key)` holds them all. Use the same set in `resultRefusal`/`flow.status`, so `waiting.who` can name the role. Optionally, let the Result be signed by the right set of people.
- **IDE impact.**
  - Before offering "Sign Result", derive the required roles from the packet's references (`g2[].artifact`, `g3[].target`; a port IR means `port-owner:<id>`). Compare them with the signer's roles in `workspace.state`/approvers, and disable Sign with the reason.
  - After a failed `flow.approve`, show `change.result.applied === false` and `change.result.approvals` as "partially applied". Do not show "approved".

### C-2 (F2 confirmed). A person's hand edit in an in-place flow B is not protected: `generate`, any other flow's Result, or a `discarded`/`absorbed` Result overwrites it silently.
- **Severity:** high (silent loss of the person's work). **Confidence:** VERIFIED-BY-TEST (C-2a, C-2b) and VERIFIED-BY-READING.
- **Evidence.**
  - Flow B in place never declares its files (`hand.declare` is never called from `backport/`, `change/` or `flow/`).
  - So `stateOf` gives `edited` (`generate/write.ts:147`). `Implementer.implement` holds only `person | needs-revalidation | in-change` (`implement.ts:383`). An `edited` model unit falls through to the cache branch (`implement.ts:405`) and is overwritten with the engine's bytes for the same key, or is rewritten by the model.
  - `diff.patch` is read only by the diff reader (`backport/reader.ts:57`). It is never compared with the disk, and never reapplied on a rebase or a retry.
- **C-2a.** Open a flow B with an edit, then call `generate.run ios`:
  ```
  edit still on disk: false ; diff.patch still has it: true ; flow status: read
  ```
  The flow goes on as if nothing happened. Its later checks (`runOnCode`) test the engine's bytes, not the person's.
- **C-2b.** A neutral flow names one file (`files: [NoteEditModel.swift]`). Its `discarded` Result calls `restoreDrift(root, target)` (`result.ts:233`), which reverts **every** restorable edited file of the target: here an unrelated edit to `NoteInvariants.swift` was lost. `absorb()` ends with the same target-wide `restoreDrift` (`result.ts:182`). Any other flow's Result also calls `generate` on both targets, with the effect shown in C-2a.
- **Fix.**
  1. Make `startChange` in code mode declare `change.files` as `in-change` (`hand.declare`), and clear them in the Result (absorb, discard, platform-only).
  2. Restrict `restoreDrift` in `carry` to `change.files`.
  3. At every step that reads the code (check, result-packet, result), compare the current bytes with the post-image of `diff.patch`. Refuse, or ask, when they differ.
- **IDE impact.**
  - Until this is fixed, block `generate.run`, and the Result of any other flow on the same target, while a flow B is open in place. Or ask the user to `hand declare` the files first.
  - Snapshot the edited files client-side when a flow B starts (the guide already says the engine does not serve the pre-edit bytes).
  - Before `flow.approve` with `fate: discarded`/`absorbed`, list every edited file on the target that would be reverted.

### C-3. A Result signed before its base moved cannot be finished after a rebase (dead end), and the frozen IR keeps a G2 approval that was moved to `voided/`.
- **Severity:** high. **Confidence:** VERIFIED-BY-TEST (C-8).
- **Scenario.** A spec flow from an intent has its Result applied (`status: result`). Then some other IR version is frozen (another flow's Result, or a merge). `fallBehind` (`change/base.ts:89-110`) moves the Result's approvals, **including the G2 approvals of versions that stay frozen**, into `.sherpa/changes/CH-n/voided/`, and deletes the Behavior.

  `rebase` (`base.ts:141-157`) sends the flow back to `scenarios`. The person re-signs Behavior; `signBehavior` writes a lock operation on the **frozen** file (`loop.ts:244`, through `applyAndRecord`). Then `flow.status` says `revise`, and `changeRevise` throws on every `flow.next`:
  ```
  after rebase: CH-1 has no draft of notes.feature to revise: notes.feature is frozen | phase ir revise behavior
  notes.feature's frozen.approval: G2-notes.feature-4d49e4799a8f exists in approvals/: false
  ```
  A new Result skips frozen drafts (`result.ts:206`), so nothing ever re-approves G2 of `notes.feature@0.2.0` or `notes.app@0.2.0`. The project holds frozen versions whose approval records no gate can find. Flow B behaves the same way, because its rounds also carry a Behavior.
- **Fix.**
  - In `fallBehind`, do not void the G2 approvals of versions in `change.made`: they are the flow's own frozen work, as `behindReason` already treats them. Void only the G3 approvals and the decision.
  - In `rebase`, when `before` is `result`/`done`, go back to `ready`/`token`/`neutral` (re-stage the Result) and not to `scenarios`: the Behavior scenarios are already frozen and locked.
- **IDE impact.** For a flow that is `behind` with `voided[].what === "result"`, warn before `flow.rebase` that the flow may not be finishable. The safest recovery today is a new flow. Show the dangling `frozen.approval` IDs as a project problem.

### C-4. A "read" mutates: `flow.status` (and `change.status`) runs at once beside the write queue, makes a running Result behind its own freezes, and deletes the signed Behavior.
- **Severity:** high (silent loss of a signed decision; triggered by the IDE's documented polling). **Confidence:** VERIFIED-BY-TEST (C-9).
- **Evidence.**
  - `flow.status` is `reads: true` (`rpc.ts:247-256`). Reads skip the queue (`rpc.ts:1030`).
  - It calls `changeStatus` → `look` → `guard` (`change/base.ts:116-134`). `guard` **writes**: `fallBehind` saves the record and renames approval files.
  - `signResult` keeps `made` in memory until its very end (`result.ts:409-425`). So during a Result, `behindReason` sees the flow's own new frozen versions as "frozen since the Change started".
- **What happens.** C-9 calls `flowStatus` from the progress callback at the apply-phase `generate` part, which is what the server does when a read arrives between the awaits of the write:
  ```
  status seen by the poll: behind | after: result | behavior kept: false | voided: ["behavior of round 1","result"] | before: ready
  ```
  The Result then finishes and sets `status: result`, but the Behavior signature is gone from the record, `voided` claims a Result that is still there, and `count.decisions` drops from 2 to 1. The IDE guide (§5, l.148) tells clients to read `flow.status` after every `stage`, `waiting` or `workspace` event, so a second window or another client's call is enough.
- **Fix.**
  - Persist `made` after each `freezeStep` (`saveChange` inside `freezeStep`'s apply branch).
  - Make the read path side-effect free: `look` should compute `behind` without `fallBehind`. Do the persistence in the next write (in `guard` only).
  - Or mark `flow.status` and `change.status` as writes. That costs latency.
- **IDE impact.** Do not call `flow.status` for a flow that has a running `flow.approve`, `flow.next` or `flow.result` call (track its call ID from `stage` events). Show the progress events instead, and read the status after `finished`/`failed`.

### C-5. The flow facade deadlocks when a staged packet goes stale (Result or G1). It is also stuck with the fate chosen at `flow.next` time.
- **Severity:** high for IDE clients (the documented loop cannot get out). **Confidence:** VERIFIED-BY-TEST (C-7) for the Result; VERIFIED-BY-READING for G1.
- **Evidence.**
  - Once `asked` is set, `flow.status` returns `waiting: approve` with that hash (`flow.ts:129`, and `:238` for the brief). `flowNext` runs nothing while a non-unblock act is waiting (`flow.ts:266`).
  - `flowApprove` refuses any other hash (`flow.ts:409`). With the asked hash, `signResult` re-stages and refuses because the world changed. That happens before the signature, so the catch at `flow.ts:427-433` (which drops `asked` only for a signed, partly applied Result) leaves `asked` in place. Only a `behind` (via `fallBehind`) or a successful approve clears it.
- **C-7.** One G3 approval of the other target is removed (it was voided by another flow's rebase, or deleted):
  ```
  approve error: the Result of CH-1 is sha256:1de5…, not sha256:6a8d…: … ask for its packet again
  after: waiting {"what":"approve","packet":"sha256:6a8d…"}   next ran: null
  ```
  The guide (§4, l.132) tells the IDE to "read `flow.status` again", which returns the same stale hash forever.
- **Same for G1.** Answering a brief question (`question.close`) changes the brief, so the G1 packet changes and `gateApprove` throws. `asked.what: "brief"` stays.
- **Fate.** The fate of a neutral flow is fixed by whoever ran `flow.next`. `flow.approve` with another fate is refused, and no facade method re-stages.
- **Fix.**
  - In `flowApprove`, on a hash mismatch from `signResult`/`gateApprove` (before signing), delete `asked` and rethrow. `flow.next` then re-stages.
  - Or let `flow.next {fate}` re-stage when `waiting.approve === "result"` and the fate differs or the hash is stale.
- **IDE impact.** Workaround today: call the advanced `flow.resultPacket` (re-stage), then the advanced `flow.result {packet: newHash}`, bypassing `flow.approve`. For G1, use `gate.packet` and `gate.approve`, then fix up nothing: `flow.status` will see the approval. Detect the case as `flow.approve` failing with "is not what it is now" while `waiting.packet` is unchanged.

### C-6. Exception `freeze` makes any change "ready", even with no draft. The Result then says "absorbed" and silently reverts the edit (F4, confirmed in a stronger form).
- **Severity:** high (the packet the person signs lies). **Confidence:** VERIFIED-BY-TEST (C-4) and VERIFIED-BY-READING.
- **Evidence.**
  - `decideException` sets `status = "ready"` unconditionally (`loop.ts:389`).
  - A code edit to a domain, port or composition file goes straight to an exception at open (`loop.ts:76-80`).
  - `fateOf` forces `absorbed` for `ready` (`result.ts:93-96`). `absorb()` only keeps units whose key changed (`result.ts:178`); with no draft, none did. Then `restoreDrift` reverts the file (`result.ts:182`). The packet text still says "Your edit on ios is absorbed: its file is written again from the specification, starting from what you wrote" (`result.ts:345`).
  ```
  packet fate: absorbed ; text says absorbed: true ; g2: 0
  edit still on disk: false ; outcome: result: absorbed; 0 approval(s) given by one decision
  ```
- **Related, by reading.**
  - The same "absorbed" claim applies to a backport's edit in any unit whose slice the new IR does not change: those bytes are reverted too, and the packet does not say which files.
  - With a draft that failed C2 (`disagree`), "freeze" relies on G3 to catch the buggy bytes, which `absorb` makes the model's starting point. It is caught only if the tests cover it (F4 as suspected: INFERRED).
  - In Spec mode, an exception "freeze" gives `ready` without `verify.ok`. `resultRefusal` then refuses (`result.ts:75`) while `flow.status` keeps offering `result-packet`: a stall of the same shape as C-8.
- **Fix.**
  - In `decideException("freeze")`: with no draft, set `neutral` (fate then platform-only or discarded); with a draft in Spec mode, set `revised` so Verify runs.
  - In `fateOf`/`resultText`, list per file whether its bytes are kept, used as a starting point, or reverted.
- **IDE impact.** On an exception packet for a non-feature edit, do not offer "freeze", or warn that the edit will be reverted. Show `packet.result.files` against the list of files actually kept.

### C-7. A flow waiting for its Result does not hold its IR: a second flow (or a direct `ir.freeze`) can take the same draft.
- **Severity:** medium-high. **Confidence:** VERIFIED-BY-TEST (C-10).
- **Evidence.**
  - `SETTLED = ["ready","neutral","closed","done"]` (`backport/change.ts:23`) dates from M8, when `ready` meant the end. In M13, `ready`/`neutral` are the states *before* the Result.
  - The "has a change open already" guards (`change/change.ts:259,267`, `loop.ts:66`) and `freezeBlocked` (`change.ts:294-296`) all treat them as settled.
  - C-10: flow X is at `ready`, waiting for its Result. `flow.start {mode: spec, irs: [notes.feature]}` succeeds as `CH-2 ir-edit revised` on X's draft. CH-2 can `ir.edit` X's Behavior-signed draft and freeze it under its own Result. X then falls behind and hits C-3. A neutral flow B at `neutral` likewise lets a second code flow open on the same files, which feeds C-2.
- **Fix.** Use a separate set for "holds its IR" that adds `ready`, `neutral` and `token` (everything except `closed` and `done`) in the four guards.
- **IDE impact.** Before `flow.start`, refuse client-side when any flow in `workspace.state.changes` has the same IR and is not `closed` or `done`. Hide "freeze" on IRs held by a flow.

### C-8 (F5 confirmed, plus ID reuse). A worktree flow starts from `HEAD` but takes its base from the working tree, and the main tree hands out the same CH-n again.
- **Severity:** medium. **Confidence:** VERIFIED-BY-TEST (C-5).
- **Evidence.** `baseOf(root, …)` runs on the main tree (`change/change.ts:57`) before `git worktree add … HEAD` (`:62`). The record is saved only in the worktree, so `nextId(root)` and every `listChanges(root)` guard do not see it.
  ```
  worktree flow: CH-1 behind notes.domain@0.1.1 is gone
  main-tree flow: CH-1 on notes.feature while CH-1 on notes.feature is open in the worktree
  ```
  Any uncommitted frozen work (a Result applied and not yet committed) makes the new flow behind before its first step. Its diff is also applied to the committed bytes, not to the working copy the person diffed. Two flows with the same ID on the same IR then collide on merge (`.sherpa/changes/CH-1.yaml`). No test in the repository covers worktrees.
- **Fix.**
  - Refuse `worktree` when `git status --porcelain` shows changes under `.sherpa/` or the target root. Or compute `baseOf` in the worktree after `worktree add`.
  - Write a stub record (or reserve the ID) in the main tree, so `nextId` and the one-flow-per-IR guards see the worktree's flow.
- **IDE impact.** Offer `worktree` only on a clean tree. Track worktree flows yourself (they need a second `sherpa serve --root <worktree>`), and never start a main-tree flow on an IR held by one.

### C-9 (F3 confirmed). A spec flow from an intent whose scenario writer keeps no scenario stalls with `waiting: null`.
- **Severity:** medium. **Confidence:** VERIFIED-BY-TEST (C-3); it reproduces the `it.skip` in `test/change.test.ts:571`.
  ```
  status: ir revise null | next: threw: … no draft of notes.feature to revise: notes.feature is frozen | next again: (same)
  ```
- **Cause.** `proposeForChange` sets `behavior` with no draft (`loop.ts:216`). `specStatus` maps `behavior` to `revise` (`flow.ts:167`) for intent flows. The code-mode branch checks "frozen means check" (`flow.ts:146`), but the spec branch does not.
- **Fix (smallest).** In `specStatus`, when the IR is frozen at `behavior`, return `waiting {who: person, what: "intent"}`, and let `setIntent` accept `behavior` with no draft (a new round within `limits.rounds`).
- **IDE impact.** Treat "`waiting: null` and `flow.next` throws the same error twice" as a stall. Offer "Close flow". There is no close act for a non-exception flow in the facade, so this is a manual record edit, or abandoning the flow.

### C-10. One Result signature yields every G2 and G3 approval, while the person sees counts only; the G3 packet is not hash-bound to what was staged.
- **Severity:** medium. **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - The Result text gives, per G3, "N test(s) passed, M scenario(s) traced, K note(s) of the reviewer" (`result.ts:344`). The G2 audit is the Behavior story of the drafts; dependents get a single line.
  - At apply, a G2 approval is checked against the staged `packetHash` (`result.ts:152`). A G3 approval is checked **only** against the code hash (`result.ts:270-272`): the G3 packet recorded (findings, risk review, traced data) is whatever G3 produces at apply time, and the person never saw it in full.
  - The approval records (`gates/approvals.ts:112-126`) carry no link to the Result decision. An auditor sees `G3-…@android by: sample-developer` and cannot tell it came from one signature over a summary.
  - With C-1 fixed by widening roles instead of checking them, an iOS expert would approve Android G3.
  - On the sample, one signature gives 4×G2 and 8×G3 (0170).
- **Fix.**
  - Put each G3 `packetHash` into `ResultObject.g3` and compare it at apply, as G2 does.
  - Add `decision: {change, result}` to approvals given by a Result. Include it in `signedPart`, or as a separate signed field.
  - Show the blocking findings (not only counts) in the Result text.
- **IDE impact.** In the Result view, expand each G2 and G3 line with `gate.packet` (G3 packets on demand) before Sign. Label approvals given via a Result as "via CH-n" by matching `change.result.approvals`.

### C-11 (F7 confirmed). A packet's text is never persisted; a signature is over an object nobody can show again.
- **Severity:** medium. **Confidence:** VERIFIED-BY-READING (`backport/change.ts:134` `asked` holds a hash; `ResultRecord` holds `hash` only; the guide §4 l.132 admits it).
- **Consequences.**
  - **Audit.** A `ResultRecord` signature is over `resultHash(ResultObject)`. The object and the text exist only in memory and in the client. Re-staging later gives another hash as soon as anything moved, so what the person signed cannot be reproduced. Behavior is re-derivable from the IR. The Result is not.
  - **Clients.** After a restart, the IDE must re-stage with the long `flow.resultPacket`, which costs time and possibly model calls if caches were cleared. If the hash differs, it is stuck in C-5.
- **Fix.** Write `.sherpa/changes/CH-n/packets/<hash>.md` and `<hash>.json` (the `ResultObject`) when a packet is staged (`resultPacket`, G1 `gatePacket` from the flow). Add a `flow.packetText {id, hash}` read.
- **IDE impact.** Cache `result.text` from `flow.next` keyed by hash, and persist it locally. Never offer Sign for a hash whose text you do not hold.

### C-12. A token Result writes the token file as it was when the flow started (a full-file overwrite).
- **Severity:** medium. **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `tokenEdit` captures `after` as the whole token JSON (`change/token.ts:107,121`). `carry` writes it verbatim (`result.ts:229`).
  - The token file is project-wide, and the one-flow guard is per IR. Neither the base nor `behind` covers token files.
  - A token change on another feature, merged between this flow's start and its Result, is silently reverted. Every target is then regenerated from the reverted tokens.
  - `tokenEdit` also writes the project's token file temporarily during `changeStart` (`token.ts:109-119`). A crash or a concurrent read in that window sees a modified token file.
- **Fix.** At Result time, re-read the token file and apply `token.edits` (the per-token before/after); refuse if `before` no longer matches. Do the template proof in a copy.
- **IDE impact.** Do not run two token flows at once, even on different features.

### C-13 (F6 confirmed). No default `budgets.change`; the per-run budget resets on every `flow.next`.
- **Severity:** medium (unbounded spend on a looping flow). **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `changeBudget`/`changeCaps` return when `budgets.change` is absent (`api.ts:1015,1311`; `capsOf` in `change/session.ts:118-122`). The sample config has none (`examples/notes/.sherpa/config.yaml:33`).
  - The `run`, `ir` and `gate` budgets are counted in memory by the `ModelRunner` (`model/runner.ts:211-220`), so they reset with each RPC call.
  - Caps are not checked at all for the flow steps `interview`, `g1`, `write` and `check`, nor for the generate inside the Result.
- **Fix.** Default `budgets.change: {soft, hard}` in config loading, and sum the flow's run log in `flowNext` before every step.
- **IDE impact.** Show `flow.cost` on each `flow.next`, and offer a client-side stop threshold.

### C-14. Exception `close`/`park` leaves the draft in place: an orphan draft that blocks later code flows.
- **Severity:** medium. **Confidence:** VERIFIED-BY-READING.
- **Evidence.** `decideException` only changes the status (`loop.ts:384-393`). The bumped draft with its scenarios (and locks) stays in `.sherpa/ir/<file>.yaml`. Then:
  - `openChange` refuses any new code flow on that IR ("is a draft: a change starts from a frozen version", `loop.ts:65`);
  - a spec flow on it becomes an `ir-edit` that adopts someone else's abandoned scenarios.

  "Close the change with no patch of the specification" is not what happens on disk.
- **Fix.** On `close`/`park`, revert the draft to its last frozen version through a recorded operation, or keep it explicitly parked and refuse adoption.
- **IDE impact.** After a close or park, show the leftover draft and offer `ir`-level cleanup.

### C-15. Partial failure after the signature leaves work only in per-machine caches. *(INFERRED from reading.)*
- **Severity:** medium. **Confidence:** INFERRED.
- **Evidence.**
  - In an `absorbed` Result, `absorb()` rewrites the lock to the person's bytes.
  - `materialize` turns stale units into stubs and moves the bytes to `.sherpa/cache/previous/<target>/…` (`write.ts:184-188`). That folder is git-ignored and per machine.
  - If the generation then fails (a gap, `needs-human`, a cancel), `carry` throws with the person's file replaced by a stub on disk (`result.ts:244-246`). The edit survives only in that cache and in `diff.patch`. Nothing reapplies it on retry (see C-2).
- **Fix.** Before `absorb`, copy `change.files` into `.sherpa/changes/CH-n/before-result/`. On failure, restore them.

### C-16. Other gaps (low).
All VERIFIED-BY-READING unless marked otherwise.
- **`unifiedDiff` makes diffs `git apply` refuses.** It emits a phantom empty context line at the end of the file (`backport/diff.ts:6-7`: the trailing `""` from `split`). An edit within 3 lines of EOF gives a diff `git apply` refuses (found while writing C-5; verified by running it). It is used by G0's change case (`eval/run.ts:282`) and the tests, and its output must be accepted by the worktree path (`change.ts:70`).
- **No process lock.** Two `sherpa serve` processes, or the CLI beside a server, on one root have no lock at all. `writeText` is a plain `writeFileSync`, not an atomic rename (`store.ts:57-60`), and every step does a read-modify-write of `CH-n.yaml` (`mark`, `saveChange`). Lost updates and half-written YAML are possible. INFERRED.
- **Stale-record writes.** `proposeForChange`, `checkChange` and `setIntent` load the record at the start (`guard`), await a model or tool, then save that object. A `fallBehind` written meanwhile by a read (C-4) is overwritten. It heals at the next `guard`, but approval files already moved to `voided/` stay there.
- **`base` (-32001) is optional,** and for `flow.*` it covers only `CH-n.yaml`. It does not detect project-level staleness (the Result hash does that, at the cost of C-5).
- **Exit 4 (paused)** inside `flowNext` re-runs the whole step, because `mark` is skipped. That is fine for staged steps (`result-packet`, `verify`). It is unverified for `write`/`interview`, which write drafts and transcripts as they go. INFERRED; worth a resumability test.
- **`answerProblem` does not re-check roles** (`answers.ts:33-41`). A Result or Behavior counted as a decision only needs the signer to be listed, not to hold a role that may give it. Minor, but it lets C-1's signed record count as a decision.

---

## Concurrency summary (item 5)
- **Two flows, one server.** Writes are serialized, but reads that write (C-4) break the serialization. Any freeze by flow Y makes every other open flow behind (`behindReason` compares all frozen versions, `base.ts:66-83`) and voids their Behavior. Combined with C-3, that can leave flow X unfinishable. Combined with C-2, Y's Result overwrites X's in-place edits. Combined with C-7, X and Y can even share a draft.
- **Two clients, one server.** Ordering is fine. The second window's polling is the C-4 trigger.
- **Two servers or CLIs.** No lock (C-16).
- **`docs/parallel.md`** describes development streams in git worktrees, not runtime concurrency. It does not mitigate any of the above.

## Lock format 2 states (item 4)
- **`edited`.** Treated by `generate` as writable (C-2): a lie by omission, since drift reports it but generate overwrites it.
- **`in-change`.** Correctly held, but nothing in flow B uses it.
- **`stale`.** Its bytes go to a per-machine cache (C-15).
- **`person` / `needs-revalidation`.** I found no loss.
- **`revalidate`.** Keeps the bytes and rewrites them on a failed check, as documented.
- **`stub` / `missing`.** Restored or regenerated, as documented.

## What an IDE should do now (consolidated)
1. Never poll `flow.status` while a write on the same flow is running (C-4).
2. Check signer roles against the packet's G2 and G3 artifacts before Sign (C-1).
3. Snapshot flow B's files, and block `generate` and other Results on that target while it is open (C-2).
4. Treat "approve refused as stale with an unchanged `waiting.packet`" as C-5, and use the advanced `flow.resultPacket` + `flow.result` to recover.
5. Enforce one open flow per IR client-side, counting `ready`, `neutral` and `token` (C-7).
6. Offer worktrees only on a clean tree (C-8).
7. Persist packet texts by hash (C-11).
8. Warn on exception `freeze` for non-feature code (C-6).
9. Warn before rebasing a flow whose Result was applied (C-3).
10. Show `flow.cost` and stop client-side (C-13).
