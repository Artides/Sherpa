# M9 (measurement): the judge chain on the seeded suite and on twenty sound files

2026-12-13 · integration · plan `docs/review/3-piano-rivisto.md` §M9 · study `docs/m9/study-m9.md` §5 (measures 1 and 4) · harness 0108 (`scripts/judges.ts`). Nothing in this report was changed in the engine, the prompts or the sample: changing the sample needs a new freeze, changing a prompt needs G0 again. Both are listed in §8 for later.

The held-out cases are counted only, as 0108 requires. Nothing below names, quotes or reconstructs one of them. The tuning cases and the sound files are read one by one.

## 1. What was measured

- **G0** on the pinned engine, on a copy, with M9's new cases. It passed and was accepted with the simulated key, for about $3.1. One weak point: the risk case `notes-risk-seeded` had agreement 0.5 between readings, because the reviewer raised `g2.risk:data:storeIt` in some readings. The case's labels say that finding must be absent.
- **The judge chain** (0108, run 2). This is G2's chain: the verifier and the probe on every file, and the high-risk reviewer on a file whose `risk.level` is high (in the sample, only `notes.note-store`). The chain was read three times on 60 IR files:
  - F's 40 seeded cases: 25 tuning and 15 held-out;
  - 20 sound files: the 4 frozen files of `examples/notes`, made drafts with no edit, and 16 variants made by program (restyled, one local ID renamed, or both).
  - Every reading ran in a fresh copy, so no answer came from the call cache.
- Not measured here: the cold proof, the canary, the 6.1 judge scale and a second tuning pass (study §5, items 2, 3, 5 and 6).

## 2. The numbers

| Measure | Result | M9 criterion (plan) | Verdict |
|---|---|---|---|
| Found, whole suite | **23/40** | ≥ 36/40, the only deciding criterion | fails |
| Found, tuning / held-out | 14/25 (56%) / 9/15 (60%) | held-out no more than 15 points below tuning | no sign of overfitting |
| Seen (any finding on target) | 35/40 (tuning 22/25, held-out 13/15) | reported | 12 defects seen but not blocked |
| Own recall: verifier / probe / risk | 7/40 / 20/40 / 3/40 | reported | |
| Marginal recall: verifier / probe / risk | 3 / 13 / **0** | reported; the owner decides on `advisory` | |
| Stable (same verdict in 3 of 3 readings) | **39/60** (65%) | below 90%, the policy needs two readings that agree | rule applies |
| False blocks, all sound files | **11/20** | ≤ 2/20 | fails |
| False blocks, frozen / variants | 3/4 / 8/16 | reported apart | |
| Cost / errors | $19.27 / 0 | §6 | |

Stability by set: tuning 15/25, sound 14/20, held-out 10/15. The held-out figure is the difference of the totals.

The gap between seen and found is large: 35 against 23. In 12 defects a judge names the right element but does not block on it. 8 of these are tuning cases (`f-05`, `f-09`, `f-23`, `f-24`, `f-32`, `f-36`, `f-39`, `f-40`). Three tuning cases are not seen at all (`f-06`, `f-31`, `f-38`).

## 3. The false blocks, classified

### 3.1 Where the eleven come from

A sound file counts as blocked when most of its three readings hold a blocking finding.

| File | Blocked / read | Which | What carries the block (in 3 of 3 readings unless said) |
|---|---|---|---|
| `notes.domain` | 2/2 | frozen-1, variant domain-1 | probe `InvalidNote`, `NoteLifecycle` |
| `notes.note-store` | 6/6 | frozen-2, variants port-1 to port-5 | probe `list`, `save`; reviewer `data:Unavailable` and its kin |
| `notes.feature` | 1/6 | frozen-3 (2 of 3 readings) | probe: a different set in each reading |
| `notes.app` | 2/6 | variants composition-1 and composition-2 (2 of 3 readings each) | verifier `TR-1` |

The 16 variants are taken in turn across the files. The domain has only one variant, so the port, the feature and the composition have five each. As a result, **"variants 8/16" is mostly five copies of one cause**: every port variant blocks on the same findings as the frozen port. In terms of files, 2 of the 4 files block every time they are read, and 2 block now and then.

### 3.2 The groups

Classes: **(A)** a real ambiguity in the sample: the finding is right, and the IR should say it. **(B)** a miscalibrated probe or reviewer: the IR, read with its rules (`prompts/ir-semantics.md`, which is part of every IR file) or with its pack, does say it, and the judge missed it. **(C)** something the harness's variants introduced.

**Count: 3 groups in A, 11 in B, 0 in C.** Two flaws of the harness were found along the way (§3.3), but neither carries a false block.

#### A. Real ambiguities of the sample

**A1. `g2.guess:InvalidNote` (domain; probe; frozen-1 and domain-1, every reading). What the error carries when two invariants break.** The error has a single string field:

> `- {id: invariant, type: string, title: Invariant, description: The ID of the invariant that does not hold.}`

The invariants of `Note` overlap. For example, a title of 121 spaces breaks both `titleNotBlank` (`note.title.matches("\\S")`) and `titleLength` (`size(note.title) <= 120`). The file gives no order and no rule for choosing between them. Nothing in the files refutes the finding: the interpreter never builds an `InvalidNote`, and the feature maps a failed `check` to `ValidationFailed`, which has no field. So the guess is real. It is also unobservable today: no use case raises `InvalidNote`, and the generated code only declares the type. The probe should therefore have marked it *not blocking*. That miscalibration is part of B6.

**A2. `g2.guess:list` (port; probe; frozen-2 and all five port variants, every reading). What "most recently stored" means.**

> `description: Gives every stored note, saved and archived, most recently stored first.`

The only postcondition is `noDrafts`. The file does not say whether a `save` that replaces a note moves it to the front, or whether the note keeps the place of its first save. The difference is observable: `listNotes` "Leaves out the archived notes and keeps the order", so the list on screen after an edit differs between two modules that both follow the file.

**A3. What a failed or interrupted save leaves (port).** This group covers the probe's `g2.guess:Unavailable` and the reviewer's `g2.risk:data:Unavailable`, `data:save`, `data:NoteStore`, `concurrency:save|Unavailable|NoteStore|saveWhenReady` and `lifecycle:save|NoteStore|sameContent` (frozen-2 and every port variant). The G0 risk case's `g2.risk:data:storeIt` is the same point.

> `description: The store could not read or write, or took longer than the timeout.` (`Unavailable`)
> `timing: {mode: suspending, timeoutMs: 5000, onTimeout: Unavailable}`
> `description: The store is always ready; an operation that fails leaves it ready.` (`NoteStore`: the state, not the data)

The rules settle what the caller sees, and only that: "A timeout is the port's business: the caller sees the port's error and knows nothing else." No rule and no line of the port says whether a save that ends with `Unavailable` changed nothing, wrote part of the note, or may still land later. The feature then retries:

> `handling: retry` (`StorageFailed`) · `retrySave` sends `saveTapped` · `createNote` stores a draft with `"id": ""`

So a new note whose first save timed out but landed can be stored twice. A replace cut off by the timeout or by the app being killed can damage the stored note. This is the reviewer's job, and **the reviewer is right**. The recurring "false alarm" `storeIt` in G0 is this gap seen from the feature's `createNote`. Until the port says what happens, the label `absent` on `storeIt` in `notes-risk-seeded` is itself contestable. That explains the case's agreement of 0.5 better than reviewer noise does.

#### B. The IR says it; the judge missed it

**B1. `g2.guess:NoteLifecycle` and `g2.guess:markSavedAgain` (domain every reading; feature frozen-3 once). The `ignored` pair against the `apply` rule.** The rules settle it:

> "`apply` sends an event to a domain state machine … When the machine has no transition for the event in the value's state, or the state is terminal, the use case ends with the error `else`."

The feature gives that error: `apply: {machine: domain.NoteLifecycle, event: archive, to: note, as: toStore, else: NotEditable}`. The interpreter does the same thing: in `applyMachine`, with no transition, the result is `ok: false`, and the step ends with `else`. The ambiguity is in the wording. The domain's `ignored` entry says `rationale: A draft was never stored, so there is nothing to archive.`, and two step descriptions say a note "ignores it" (`markSavedAgain`: "an archived note ignores it"; `markArchived`: "a draft or an archived note ignores it"). Also, `ir-semantics.md` says of a domain machine "Same choice of transition as above", which brings in the screen rule "the pair must be listed under `ignored`, and then nothing happens". That sentence of the semantics page is what misleads the probe. It is an engine text.

**B2. `g2.guess:Note` (domain; 1 to 2 readings each). Code points, the ID, line breaks.** The rules say "`size(text)` counts Unicode code points". The probe prompt says that "who gives an entity its ID" is decided by the files that use the domain: "Do not ask those of it". The rules also say "In an input with `lines: single`, every line break … becomes one space".

**B3. `g2.guess:save` (port; every reading). A non-empty ID that no stored note has.** The rules: "A port operation's description, preconditions and postconditions are all that is promised; what a module people own does beyond them is not part of the specification." The feature cannot send such an ID: `editNote` requires `wasStored` (`note.id != ""`), and its notes come from `list`. The finding is consistent and cheap to remove, so a clarification can ride in the A freeze (§8.2). The class is still B: the file plus its rules settle it, and no scenario or user can observe the difference.

**B4. `g2.guess:NoteStore`, `g2.guess:ready`, `g2.guess:notes.note-store` (port). Overlapping calls; notes kept across a restart.** The port says `threading: {call: any, completion: caller}`, and no rule promises an order between overlapping calls. By the ports rule above, none is promised. The feature never overlaps calls:

> `rationale: While a note is being archived no action is offered.` · `rationale: While the note is being stored the inputs and actions are disabled.`

Survival across a restart: `description: Keeps notes on the device and gives them back.`

**B5. `g2.guess:hasId` (port variants 1 and 3, once each). Whether a generated ID is unique.** The domain says `identity: id`, and the rules: "`identity` names the field a store uses to find an entity again".

**B6. `g2.guess:storageNotice|loadError|notEditableNotice|saveNotice|lockedNotice|NoteList` (feature frozen-3, reading 0). What "announced when shown" means.** The IR says `accessibility: {announce: true}`. The packs settle it: iOS: "A node with `accessibility.announce` posts its text when it appears"; Android: "A node with `accessibility.announce` is a live region". **The probe is not given those lines.** `probe()` in `src/core/gates/g2.ts` sends only `pack.yaml` (`packText`), not the implementer skill. The miscalibration is in what the probe reads, not in the IR.

**B7. `g2.guess:newNote|existingNote` (feature frozen-3, reading 0). The scope of a route's `params`.** The rules: "every argument of its effects is computed from the values before the transition (state, parameters, fields, derived values, event parameters)", and "`navigate` with a `push` route opens the target screen on top with the route's `params`". The `note` of `existingNote` is the event parameter of `noteTapped`.

**B8. `g2.guess:NoteEdit` (feature frozen-3, reading 0). The editor's fields after a configuration change.** The Android pack's state holder is a `ViewModel` ("The class extends `ViewModel` and holds one `MutableStateFlow`"), which survives the change. iOS has no such change. As in B6, this line is in the skill, which the probe is not given.

**B9. `g2.guess:NoteList` (feature variant 1, one reading). `noteTapped` while archiving.** The IR lists it: `- states: [archiving] events: [notesLoaded, loadFailed, retryTapped, addTapped, noteTapped, …]`.

**B10. `g2.guess:bodyInput` (feature variant 4, one reading). The body input while saving.** The IR: `enabledWhen: state == "editing"`.

**B11. `g2.rule:TR-1:start|notesFeature|notesFeatureItem` (composition variants 1, 2 and 5; the verifier). Element titles read as user texts.** TR-1 is about views: "No element of a view holds the text itself." The rules: "A composition has no screens and no state of its own: what the user sees is what the features it composes say." The `title:` of `notesFeature` and of `start` is IR metadata, like the title of every element. The trigger is the wording added to `prompts/verify-rule.md` in 0059 §11: "Only a feature (its screens and view elements) and an app's composition show anything to a user". It sends the verifier looking for texts in a file that has no view. The finding never came up on the frozen composition (0 of 3 readings). It did come up on 3 of its 5 variants (6 readings). The variants carry exactly the same data, so this is the verifier's instability made visible, not something the variants introduced.

#### C. Introduced by the variants

No group. The harness has two flaws that do not change any verdict:

- **A rename also rewrites prose.** `renamed()` replaces whole words everywhere in the file. Renaming the state `ready` also rewrote three descriptions: "The store is always readyItem; an operation that fails leaves it readyItem", and "the store stays readyItem" in the two transitions. Variants port-2 and port-5 are therefore not strictly "the same data". Their findings are the frozen port's, so no verdict moves.
- **The variants are weighted unevenly** (§3.1): the domain has 1, each other file 5. One file's findings fill 5 of the 16 variants.

### 3.3 What the plan's label rule makes of the eleven

The plan says (§M9, false blocks): "a finding that holds is a true defect of the sample, it is corrected and that IR leaves the count". Eight of the eleven blocked files carry an A finding in every reading: the domain's 2 and the port's 6. Once the sample is fixed and frozen again, those files leave the count. That leaves **3 refuted false blocks among 12 sound files**: frozen-3 (B1, B6–B8) and composition-1 and composition-2 (B11). That is still above the plan's ≤ 2.

The A fix alone also does not unblock the domain and the port. In every reading they also carry a B finding: `NoteLifecycle` on the domain, `save` and `NoteStore` on the port. Both halves of §8 are needed.

## 4. Stability

39 of 60 files got the same verdict in all three readings (65%). The plan's rule is below 90%. Below that, "the policy attests only on two readings of the chain that agree", which doubles G2's cost (+$0.12–0.30 a freeze). That rule applies.

The instability sits in the probe on the feature and in the verifier on the composition. The domain and the port are perfectly stable, and stably wrong: their findings recur in 3 of 3 readings, which is what one expects of real gaps (A) and of rules the probe consistently misreads (B1, B3, B4).

As a proxy for two readings that agree, I counted the findings blocking in at least 2 of the 3 readings. On that count, frozen-3 and every feature variant stop blocking. The domain, the port and composition variants 1 and 2 keep blocking: 10/20 instead of 11/20. Agreement between readings removes the noise, not the systematic errors.

## 5. Each judge's value

- **The probe** carries the chain: own 20/40, marginal 13/40. It is also the source of 9 of the 11 false blocks: every block on the domain, the port and the feature. Its two systematic faults:
  - It asks questions the rules answer (B1–B5, B7). Its prompt says "A question these rules answer is not a gap", but that is not enough.
  - It is not given the part of the pack that answers (B6, B8).
  - On top of these, `probe()` merges four calls (two targets × two readings) and marks a guess blocking when **any** of the four calls says so (`entry.blocking ||= …`). A single call that over-rates a guess blocks the file.
- **The verifier**: own 7/40, marginal 3/40. It caused 2 false blocks, both on TR-1 in the composition (B11).
- **The high-risk reviewer**: own 3/40, **marginal 0/40**. It reads only the port, so only the cases on that file. Every defect it found, another judge also found. It adds no false block of its own: the probe already blocks the port in every reading. And what it raises on the sound port is real (A3). With about ten defects of a kind, the plan says these figures "do not distinguish 0.7 from 0.9". A marginal of 0 on one file's cases is not evidence that the reviewer is useless. It is evidence that, on this suite, the probe asks the same questions first.

## 6. Cost

| Item | Measured | Study / plan estimate |
|---|---|---|
| G0 on the pinned engine, accepted | ~$3.1 | $3–5 a run (study §5, 1) |
| Judge chain, run 2: 60 files × 3 readings, 0 errors | $19.27 ($0.107 a reading) | $6–12 at M7's G2 cost; ceiling $18–27, $0.10–0.15 a reading (plan) |
| **Total in this report** | **~$22.4** | M9 total $32–58, stop at $60 |

The chain cost more than the study expected and as much as the plan's ceiling. The cost of earlier harness runs is not among this report's inputs. The cost is not split by judge: the harness deletes each copy with its run log. At M7's measured Fable price (about $0.08 a call), the reviewer's share of run 2 is estimated at $3–5. Re-measuring after §8 costs about $23–25: G0 again (~$3–5) and one full chain run (~$19–20).

## 7. Which M9 stops apply

- **"Chain under 36 of 40 even after the 6.1 scale"**: 23/40, and the 6.1 scale has not run. The first half of this stop is reached. Before declaring it, the plan requires the judge scale (Haiku low → Haiku medium → Sonnet) on the judges that miss. If the scale does not reach 36, the policy cannot be activated, the plan goes on in shadow, and D-17 applies.
- **"More than 2 false blocks of 20 even after a revision of the checklists"**: 11/20 raw, 3/12 after the label rule (§3.3). The revision has not been done, so this stop is reached pending §8. If it holds after the revision, the outcome is the same: shadow, D-17.
- **Stability < 90%**: applies. This is not a stop: the policy then requires two readings that agree (§4).
- **Overfitting** (held-out more than 15 points below tuning): does not apply (60% against 56%).
- **Spend over $60**: not reached (~$22.4 here). The owner's standing instruction removed budget stops on model runs, so the cost is reported, not enforced.
- The study's own stops (§4: mutation score under 0.8, drift of generated files): not touched by this measure.

## 8. Next steps, ranked

### 8.1 (B) Recalibrate the probe: prompts and what it reads. Needs G0 re-acceptance and a new judges run.

This is the largest lever: 9 of the 11 false blocks, and every B finding that keeps the domain and the port blocked after the A fix.

1. `prompts/ir-semantics.md`, under **Domain state machine**: say that `ignored` on a domain machine only documents a pair, and that an `apply` of an ignored pair still ends with its `else` error, like a terminal state. This removes the conflict with the screen rule "then nothing happens" (B1).
2. `prompts/ir-semantics.md`, under **Ports**: "`threading` says from where an operation may be called and where it completes; it promises no order between overlapping calls, and none is to be asked of the port. A behavior the port does not promise, for an input the feature never sends, is not a gap." (B3, B4)
3. `prompts/probe.md`: before a guess is listed, the probe names the rule of "How an IR is read" it checked. Before a guess is marked blocking, it names the two observable behaviors: a scenario step, or something a user sees, reachable through the files that use this one. If it cannot name them, the guess is not blocking. (B2, B5, and A1's severity)
4. What the probe reads: give it the implementer skill of each pack next to `pack.yaml` (B6, B8). This is an engine change in `probe()` (`src/core/gates/g2.ts`). The skill files become part of the probe's G0 group.
5. Aggregation (engine): a guess blocks only when at least 2 of the probe's 4 calls mark it blocking, not any one. See the owner's decision in §8.5.

### 8.2 (A) Clarify the sample. Needs a new freeze (a human gate).

- **Port** (`note-store.port.yaml`, a new version):
  - On `Unavailable`, or as a postcondition-like sentence of `save`: "A save that ends with `Unavailable`, by a failure or by the timeout, has changed nothing and has no later effect: the stored notes are as they were before the call. A save that returns has stored the note, and it is kept when the app is closed or killed." (A3, and B4's restart question.)
  - On `list`: "most recently saved first: a note's place is the time of its last save that returned, so a replaced note moves to the front." (A2)
  - Optional, to remove B3 for good: "A note whose ID no stored note has is stored under that ID." The other way to say it would be a precondition, which CEL cannot express against the store.
- **Domain** (`notes.domain.yaml`): either "the ID of the first invariant, in the order written, that does not hold" on `InvalidNote.invariant`, or remove `InvalidNote`, which nothing uses (A1). Optionally, change the `ignored` rationale to "…so there is nothing to archive: an `apply` of archive to a draft ends with its `else` error" (B1's wording).
- **Feature** (optional, same reason): change the step descriptions "an archived note ignores it" and "a draft or an archived note ignores it" to "has no transition on save/archive, so the step ends with `NotEditable`".
- **Effect**: the port's and the domain's hashes change. The feature's and the composition's `requires` snapshots are refreshed, and G3 of the touched files is approved again. After the freeze, re-check the label of `g2.risk:data:storeIt` in `notes-risk-seeded`: once the port promises that a failed save had no effect, `absent` is right. If the reviewer still raises it then, it is a B miscalibration, and `prompts/review-risk-spec.md` gets the line "a failure the port promises has no effect is not a data risk".

### 8.3 (B) Fix the verifier's reading of TR-1 on a composition. Needs G0 and the judges run.

`prompts/verify-rule.md`: replace "Only a feature (its screens and view elements) and an app's composition show anything to a user" with "Only a feature's screens and view elements show anything to a user. The `title` and `description` of an element, in any file, are for the people who read the IR. A composition has no view, so a rule about the texts of a view is about nothing in it." (B11). Check G0's `notes-verifier-labels` (`^g2\.rule:TR-1:` absent) against the new text.

### 8.4 The harness, then one re-measure. No G0 for the harness itself.

- `renamed()`: rename only in ID positions (keys `id`, references, expressions), and check that every description is unchanged (§3.2 C).
- Balance the sound set by file, or report false blocks per file next to the 16.
- Add the plan's third kind of variant (scenarios rewritten with the same observations).
- Record cost per judge, and keep each call's own blocking flag for the probe (needed to measure §8.1.5).

Then: G0 again and one judges run (~$23–25). After that, the 6.1 scale on the 12 defects seen but not blocked (8 tuning, listed in §2), which is where the 13-point gap to 36/40 is. Do the scale only after the false blocks are down, because making the judges block more on a chain that already blocks 11 of 20 sound files would only raise both numbers.

### 8.5 Owner decision (engine): should G2 keep blocking on the probe's `g2.guess`?

**This is an engine decision for the owner.** The options are to keep `g2.guess` blocking, or to make it advisory until the probe is recalibrated and re-measured.

**Recommendation: keep it blocking, with one engine change.** A guess blocks only when the probe's calls agree: at least 2 of the 4, and in both chain readings once the two-reading rule applies (§4). All other guesses go to the approver as advice. Re-decide on the re-run after §8.1–8.3.

- **Why not advisory.** The probe is 13 of the chain's 23 defects found. Advisory would leave the verifier and the reviewer at about 10/40 at best. The policy cannot be activated at 23/40 anyway, so every freeze already reaches a person. A false block therefore costs that person a minute to dismiss the finding, while a missed defect costs a wrong freeze.
- **If the re-run still blocks more than 2 of 20 sound files** after the revision, the plan's stop holds: shadow, and D-17. At that point, making the probe advisory is the plan's own option for a judge that does not hold (plan §M9: "the choice of keeping a judge `advisory` is the owner's, on the report").
- **The high-risk reviewer** stays as it is until the A freeze. Its findings on the sound port are right (A3), and it adds no false block of its own.

## 9. Run 3: after the recalibration

2026-12-14 · stream `s/judges-calibration` · after 0161 (every guess goes to a person), 0162 (the probe reads the pack's skill and checks the rules first; the two new reading rules are in the probe's own page `prompts/probe-reading.md`, not in `ir-semantics.md`, so the implementer's key and the sample's drift do not move), 0163 (TR-1 on titles) and 0164 (the harness). The sample is unchanged: run 3 reads the same 60 files as run 2. The engine was pinned at `0e50e36` in a copy. G0 passed on a fresh copy of the sample and was accepted with the simulated signer. Then the chain was read three times, with the same suite, the same split, and the same blind rule.

### 9.1 The numbers, against run 2

Since 0161 every guess holds the freeze until a person closes it, so "found" and "false block" now count every guess. The column "by the calls' flag" is run 2's reading: a guess counts only when one of the probe's calls marked it blocking.

| Measure | Run 2 | Run 3 | Run 3, by the calls' flag | M9 criterion |
|---|---|---|---|---|
| Found, whole suite | 23/40 | **22/40** | 20/40 | ≥ 36/40 |
| Found, tuning / held-out | 14/25 / 9/15 | 13/25 / 9/15 | 11/25 / 9/15 | held-out ≤ 15 points below tuning: holds |
| Seen (any finding on target) | 35/40 | 35/40 | — | reported |
| Own recall: verifier / probe / risk | 7 / 20 / 3 | 7 / 20 / 2 | — | reported |
| Marginal recall: verifier / probe / risk | 3 / 13 / 0 | 2 / 13 / 0 | — | reported |
| Stable (same verdict in 3 of 3) | 39/60 (65%) | 41/60 (68%) | 48/60 (80%) | 90% |
| False blocks, all sound files | 11/20 | **8/20** | 7/20 | ≤ 2/20 |
| False blocks, frozen / variants | 3/4 / 8/16 | 2/4 / 6/16 | 1/4 / 6/16 | reported |
| False blocks by file: domain / port / feature / composition | 2/2, 6/6, 1/6, 2/6 | 2/2, 6/6, **0/6**, **0/6** | 1/2, 6/6, 0/6, 0/6 | reported (0164) |
| Cost / errors | $19.27 / 0 | $18.69 / 0 | | |

What moved:
- **The feature and the composition no longer block** in any reading. On the composition, TR-1 is gone (B11, 0163). On the feature, the questions on announcements, on the configuration change and on routes are gone (B6–B8, the skill). Only one reading of 18 kept anything blocking on the feature: frozen-3, reading 0, with three guesses no call marked blocking (§9.2).
- **The domain and the port still block in every reading**, as run 2 foresaw (§3.3): what holds them is mostly the sample's own gaps (A1–A3), which only the freeze of §8.2 removes. The B findings that held them in run 2 (`NoteLifecycle`, `NoteStore`, `ready`) are gone.
- **Recall did not move** (22 against 23). The calibration was meant to cut questions the rules answer, not to find more defects. The 14 cases short of 36/40 are still among the defects that are seen and not blocked (35 seen against 22 found). That work is the 6.1 scale of §8.4, which comes next.
- **Under the owner's rule, a held guess counts even when no call marked it blocking.** Against run 2's reading, this adds one false block. That is the frozen domain: its guesses were marked blocking by a call in 1 reading of 3, but held in all 3. It also finds two more tuning cases (13 against 11), found only through guesses that no call marked blocking. That is the cost and the use of sending every guess to a person.

### 9.2 The guesses that remain on the sound files, classified

The classes are those of §3.2: (A) a real ambiguity of the sample, (B) a judge that misses what the IR, its rules or its pack say, (C) made by the harness.

**Count: 3 groups in A, 6 in B, 0 in C.** The variants are now renamed in ID positions only, and their prose is checked word for word (0164). No variant carries a finding of its own.

- **A1 `InvalidNote` / `Note`** (domain, frozen-1 and domain-1, every reading, raised by 1 to 3 of 4 calls): which invariant is named when two break. The freeze proposal answers it.
- **A2 `list`** (port, frozen-2 and the five port variants, every reading, raised by 2 to 4 calls): first or last save. The proposal answers it.
- **A3 `save`, `Unavailable` and the reviewer's `data`/`lifecycle`/`concurrency` findings on `Unavailable`, `save`, `sameContent`, `NoteStore`** (every port reading): what a failed or interrupted save leaves. The proposal answers it.
- **B3 `save`: a non-empty ID no stored note has** (every port reading, bundled with A3 in the same guess). The answer is in the rules, but every call asks it. The proposal says it.
- **B4, now the reviewer's only.** Overlapping saves (`concurrency:NoteStore`, `saveWhenReady`), in some port readings. The probe stopped asking it. The reviewer does not read `probe-reading.md` (0162). Giving it that page is a small follow-up, and needs G0 again.
- **B5 `hasId`** (the reviewer, and the probe inside `save`): is a new ID unique. Every call asked it again of the clarified port, so the proposal answers it (`hasId`). It is not dismissed.
- **B12 `titleNotBlank`** (domain, every domain reading, 1 call, mostly not blocking): how `\\S` is escaped, and how the value is named in an invariant (`note`). The interpreter names the value after its type (`subjectName`), but no rule says so. This is an engine text. It belongs in the semantics page at the next regeneration, with 0162's two rules.
- **B13 the feature, frozen-3, reading 0** (three guesses, 1 call each, none marked blocking): `wasStored` (answered by the preconditions rule), `invalidEditIsRejected` (a scenario's `with`, computed before the event), and `createANote` (what a scenario's `expect` is: a question about tests, not about the code).
- **B14 one reading of the probe out of step** (feature variant 1, reading 1: `g2.ambiguous:ios:*` on all twelve scenarios). The two readings of one target disagreed on every scenario at once, which looks like a reading that numbered its steps differently. It is noise, and seen once.

There were also two one-off questions in A1's and A2's families (`Note.title` line breaks, `Note.id` of a saved note, and whether `list` gives archived notes) that the rules or the port's words answer. They count with B12 and B3 as judge misses.

**On the proposal** (`docs/m9/sample-freeze-proposal.md`), G2 on the clarified drafts no longer asks A1, A2 or A3, and the reviewer passes the port with advisory findings only. What the probe asked instead was narrower: a tie in the list's order, the form of a new ID, and what a cancelled call throws (a pack question). It also asked two things the owner should confirm, both written into the proposal: a new ID differs from every stored one, and a save cut short before it returns stored the whole note or nothing, with no later effect. Read as §3.3 reads it, once that freeze is approved, the domain and the port should leave the false-block count. That would leave **0/12** refuted false blocks in run 3, against 3/12 in run 2. It is not measured until the frozen sample is read again.

### 9.3 Cost

| Item | Cost |
|---|---|
| G0 on the pinned engine, accepted | ~$2.36 |
| Judge chain, run 3 (60 files × 3 readings, 0 errors) | $18.69: verifier $2.70, probe $5.17, **high-risk reviewer $10.82** |
| G2 on the proposal copy (four files, with the re-runs after each answer) | ~$1.1 |
| **Total** | **~$22.2** |

The reviewer reads only the port's cases, 7 of 60 files. Yet it is 58% of the chain's cost, at about $0.5 a reading of the port, for a marginal recall of 0/40 again. Run 2 estimated its share at $3–5. The per-judge cost of 0164 shows it is twice that. Whether the reviewer stays as it is, after the A freeze removes what it rightly raised on the port, is an engine decision for the owner (§8.5).

One overlap with another stream: the first G2 on the clarified port started while the iOS view-test stream had started a G0 case. The check that runs before each model call was done before the domain's steps and not again before the port's. That cost about $0.03, and the iOS stream's measured case may have shared the rate limit for that minute.
