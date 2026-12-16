# Correcting, expanding and continuing the brief before the IR is written

2026-12-16 · Status: **Proposal, for the owner's decision** · Merges the two product-owner proposals (developer experience; engine and governance).

**Summary.**
1. Add one act at G1, `flow.amend`: the person writes what is wrong or missing, names the entries it is about if they want, or asks the interviewer to go on.
2. Each amend runs a **round**: an incremental interview (0172) on a new transcript of the brief's chain, inside the same flow. The interviewer asks only what the amendment leaves unsettled, and a program merges the result, so every untouched entry stays byte for byte.
3. G1 runs again by itself, because the confirmation is keyed to the brief's hash. The new packet says what changed since the last packet, entry by entry, each change tied to the turn that caused it.
4. Nothing new is approved and no default is taken for the person: the amend is a recorded answer, and contradictions are asked about. Unchanged inputs still mean zero model calls.
5. It is built in Rust as `S3-00` (BR-1…BR-3), first after S7. Writing it in TypeScript now would mean porting it twice.

## 1. The problem

Today, between the end of the interview and the IR writer, the person can only confirm the brief, or answer its open questions after G1 has failed. They cannot say "R-4 is wrong", "I forgot offline mode" or "keep asking me". 0183 says "a correction is an answer, or a new intent" (`docs/decisions/0183-one-green-light.md:10`), but at G1 no act carries a correction.

Verified at `98f65f5` (the TypeScript engine, frozen as `ts-oracle`):

| What | Where |
|---|---|
| The interview ends when the interviewer says done or after `limits.questions` questions (read-backs are not counted). It then writes the brief in the same step, with no pause. Nothing records that the cap was hit. | `src/core/spec/interview.ts:304-310` |
| The cap is `limits.interviewQuestions ?? 20`. | `src/core/api.ts:346` |
| The brief writer rewrites the whole brief from the whole transcript. | `interview.ts:238-259` |
| The brief is locked to its transcript's hash (`brief/interview-hash`). The flow decides that the brief is written by the transcript's **path** only. So a turn appended later leaves the flow at `brief / unblock`, whose only act is `flow.show`. The same dead end applies to any brief that fails its checks. | `src/core/spec/brief.ts:68`; `src/core/flow/flow.ts:377,386,399-403` |
| At G1 the flow waits for `flow.confirm` on the packet hash. `question.close` is offered only after G1 has failed (`c.cause`). | `flow.ts:388-391` |
| `flow.answer` is refused unless an interviewer question is open. | `flow.ts:604` |
| `flow.confirm` refuses a stale packet, and runs G1 again from the cache. | `flow.ts:629,645-656` |
| The incremental interview already exists, but only as a new flow after G1. `startDelta` adds `<brief>.<n>.interview.yaml`, with turn numbers continuing from the chain, and is idempotent. `deltaInterview` gives each transcript its own cap. `mergeBrief` replaces entries by ID, appends new ones, keeps the rest byte for byte, requires every changed entry to cite turns of the new transcript, stamps `interview: <id>` on it, and refuses an empty merge. `writeBriefDelta` restores the brief when a merge is refused. | `src/core/spec/delta.ts:47-57,85-115,134-186,192-229` |
| The delta interviewer is told the brief is "as approved so far". | `delta.ts:76` |
| G1 makes one `g1.contradictions` call and one `g1.trace` call per statement. A trace prompt holds only that statement and its turns, and the cache key is model + label + prompt hash, so unchanged statements are answered from the cache. | `src/core/gates/g1.ts:101,134`; `src/core/model/runner.ts:207,225` |
| G1 accepts a contradiction only when an open question names both statements. | `g1.ts:112` |
| Frozen IR cites brief IDs (for example the G2 coverage finding on `R-3`), so removing an approved entry is not safe. | `examples/notes/.sherpa/findings/G2-notes.feature.yaml:6` |

Two claims in the inputs do not hold and are dropped. "Reopen" cannot be the act's name, because `inbox.reopen` already re-opens a parked question (`src/server/rpc.ts:373`). And the refusal in `changeStart` (`src/core/change/change.ts:123`) does not need lifting, because a round never starts a new change.

## 2. The developer's experience

### User stories

1. **Correct one entry.** "At G1 I point at R-4 and say in my own words what is wrong. Only R-4 changes."
2. **Add what I forgot.** "I add 'notes must work offline' without starting a new flow."
3. **Keep going.** "The packet says the interview stopped at its limit. I ask it to go on, and the interviewer already knows the brief."
4. **See what changed.** "After any change I see added, changed, withdrawn and unchanged entries, each change tied to the turn I just wrote."
5. **Trace an entry.** "I open a statement and see the turns it cites, like a blame view."
6. **No silent winner.** "When my correction contradicts an earlier answer, I am asked which one holds."
7. **Know the blast radius.** "In a new-feature flow, when my amendment touches an entry the app already approved, I am told that frozen IR depends on it."
8. **Nothing lost.** "If the engine crashes in the middle of an amendment, my words are kept and `flow next` finishes the job."

### The flow, as the person lives it

1. **The interview ends**, either because the interviewer is done or because the cap stopped it. The brief is written as it is today. If the cap stopped it, the chain entry now records `capped: true` (a program write, no model call). There is no extra "anything else?" wait: the G1 review is that moment.
2. **G1 runs** and stages its packet. The flow waits at `g1 / confirm`. The packet shows the brief, its open questions, a **cap banner** if the interview was capped, and, from the second packet on, **"Since the packet you were shown last"**.
3. **The person picks one act:**
   - **Confirm.** As today, the flow goes on to the IR writer.
   - **Amend with text.** "R-4: notes are shared per device, not per account." Optionally `--about R-4`.
   - **Amend with `--continue`.** "Ask me more." Optional text says what about.
4. **The round runs.** The interviewer asks zero or more questions. Each one arrives as an ordinary `flow.answer` wait (T-n), with options and read-backs as 0081 defines them. When the interviewer is done, or the round's own cap is reached, the brief is merged by a program.
5. **G1 runs again.** Unchanged statements come from the cache. The new packet's diff reads, for example: "R-4 changed (T-23); X-3 added (T-24); 14 unchanged."
6. **Repeat or confirm.** The person can amend again, or confirm. The confirmation is bound to the new packet hash. Then `ir / write` runs.

A correction costs one act, zero or more answers, and the confirm the person gives anyway.

## 3. The design

### The acts

| Act | RPC | CLI | Flags |
|---|---|---|---|
| Amend | `flow.amend {id, packet, text?, about?: string[], continue?: boolean}` | `sherpa flow amend <CH-n> <hash> ["<text>"] [--about R-4,G-2] [--continue]` | `base`; not `signs`; `long: false` |
| Brief diff (read) | `flow.briefDiff {id, from?, to?}` | `sherpa flow brief-diff <CH-n> [--from <hash>] [--to <hash>]` | `reads` |

`flow.amend` needs `text`, or `continue`, or both. It is accepted in these states:
- `g1 / confirm` (the packet must be the one waiting);
- `g1 / unblock`;
- `brief / unblock`, where it replaces today's dead end;
- after `flow.confirm` until the `write` step starts.

It is refused with exit 5 once the IR writer has started (`running.step === "write"` or `c.irs` set): "revise the IR, or close the flow". A stale packet is refused with `packet/stale` (exit 5), as `confirmBrief` refuses one. The command returns the flow's status, and exits 3 when a person must act.

### What the engine records and calls

1. **The act**, as one write, before any side effect (0182). The change record gets `rounds[]`, appended with `{transcript: "<brief>.<n>", packet, text, about, continue, at, by}`. `asked` is dropped. The brief's bytes at that moment are copied to `.sherpa/changes/<id>/briefs/<hash>.yaml` (committed, like the packets of S1-12), so the diff can show old text.
2. **The transcript.** `startDelta` creates `<brief>.<n>.interview.yaml`, numbered on from the chain. Its first developer turn holds the text, with `kind: "amendment"` (or `"continue"`), `about` and `packet`. The transcript turn is the recorded answer, in the person's words.
3. **Status.** `transcriptOf(c)` returns the last round's transcript when `rounds` is not empty, so `briefCovers` is false and the flow goes back to `interview / interview`. No new phase is added.
4. **The round.** `flowNext` runs `interviewDeltaRun` for a round in either kind of flow, creation or `interview-delta`. Its labels are the existing ones (`interview.delta.turn:<brief>.<n>:<turn>`, `interview.delta.brief:<brief>.<n>:<attempt>`) and they are unique per round. The cap is `limits.amendQuestions` per round. The first interview's cap is never reset.
5. **The merge.** It is `mergeBrief`, with three additions:
   - **Withdrawals.** The wire gains `withdrawn: [{id, turns}]`. Only entries born in this flow's own transcripts can be withdrawn, because nothing frozen cites them. The brief keeps them in a `withdrawn` list, so IDs are never reused and the removal stays traceable. An entry from an earlier flow is changed, for example moved to `outOfScope`, never removed.
   - **Earlier entries.** In an `interview-delta` flow, an entry born in an earlier flow may change only if `about` names it. The merge refuses anything else and sends it back to the writer.
   - **Empty rounds.** A round that changes nothing is accepted. The transcript joins the chain, and the packet says "no entry changed". This replaces the refusal "added nothing", for rounds only.
6. **G1 again.** It is the existing `g1` step: one contradictions call, plus trace calls for the changed statements only.
7. **The IR writer of a delta flow** reads the IDs added or changed by **all** the flow's transcripts, not only the last one (`irWriteDelta` today takes one transcript).

### What is unchanged

PHASES, `flow.confirm`, `flow.answer`, `question.close`, the green light, the IR writer of a creation flow, freezing, the brief schema's existing fields, exit codes, and `examples/notes`, which has no rounds and therefore no diff and no new call on replay.

### How the guarantees hold

- **One approval per flow (P-A).** An amend is a recorded answer, like `flow.answer`. The confirmation it invalidates is also a recorded answer (0183). A flow may now confirm the brief twice, which is two answers and no approval. The green light is still the only approval.
- **No default is taken for a person.** The interviewer asks; it never fills a gap. A gap left when the round's cap runs out becomes an open question (the brief-writer prompt's existing rule), and high-risk questions keep refusing a default (`brief.ts:141`).
- **Only the engine writes the brief.** The person's words go into a transcript, and the brief changes only through the writer plus the program merge, with each change citing turns. There is no edit-in-place, in the CLI or in the IDE.
- **Determinism and replay.** Every call has a fixed label and a prompt built from files on disk, so running a flow again answers from the cache. The interviewer's wording ("as written so far" before a confirmation, "as approved so far" after) is chosen by a program. Existing delta recordings keep their exact prompt.

### Contradictions

An amendment overrides only what it names, or what the writer changes while citing it. If it conflicts with any other entry, the round's interviewer asks a question within the round: "T-12 said X; you now say Y; which holds?" It does not let the last answer win. If the round's cap is reached first, the writer leaves both entries and adds an open Q-n whose `about` names both. G1 already accepts exactly that (`g1.ts:112`). G1's contradictions verifier is the backstop: a contradiction it finds fails G1, and at `g1 / unblock` the person can now amend instead of being stuck.

### Delta interviews

The same act works in a new-feature flow. A round adds `<brief>.<n+1>` after the flow's own transcript. The diff flags any changed entry born in an earlier flow: "changes the approved app brief; frozen IR depends on it". The IR delta writer then opens minor versions, as 0172 says.

### Crash recovery (P-B)

| Stop | Recovery |
|---|---|
| After the record, before the transcript | Status sees a round with no transcript. The `interview` step creates it from `rounds[].text`. |
| After the transcript file, before its first turn | `startDelta` adds the missing first turn. Today it returns early with an empty file. |
| During a model call | The answer was cached first, so the call is not paid twice. |
| During the merge | `writeBriefDelta` restores the original brief, as today. |

## 4. Rejected alternatives

| Alternative | Why not |
|---|---|
| Append turns to the first transcript, then rewrite the whole brief | Breaks `brief/interview-hash`, renumbers entries the person already read, and misses the G1 trace cache. |
| Let the person edit the brief YAML, in the IDE or by hand | Breaks "only the engine writes the brief" and provenance to turns. |
| A pause "anything else?" before every brief | Adds a wait to every flow, and the G1 review already serves. |
| A model-free direct correction (`flow.correct`) as the only mechanism | Asks no follow-up questions and cannot "keep interviewing"; it could be a later shortcut (Q4). |
| Amendments after the IR writer has run | That is revision or a new flow; going back would mean discarding drafts. |
| The last answer wins on a contradiction | That would be a default taken for the person. |
| Reusing the first interview's cap | The cap is usually spent, and a silent reset hides that it was hit. |

## 5. Plan items

They go in a new **`S3-00` group, first after S7 (after R9), before S3-01**, for three reasons:
- New behaviour is not added to the TypeScript engine during S7. Adding it now would move `ts-oracle` and mean porting the feature twice.
- S3-01 already requires a G0 re-accept, so BR-3's prompt changes can share that one real run.
- Stream I must align with the final flow surface.

Total effort is about 4–5 session-days plus the shared G0 run.

#### BR-1 The brief diff and the cap, by program
- **Traces:** this proposal, user stories 3–5; S1-12 (stored packets).
- **Evidence:** `interview.ts:304-305` (the cap is silent); `g1.ts:212-222` (the G1 packet holds the brief's hash, not its text); no read gives a brief diff.
- **Fix:** program changes only, no model call:
  - write `capped: true` on the chain entry when the cap ended a transcript;
  - copy the brief to `.sherpa/changes/<id>/briefs/<hash>.yaml` whenever G1 stages a packet;
  - add `flow.briefDiff` (added, changed, withdrawn and unchanged entries, with their turns and `interview`);
  - add to the G1 packet text a cap banner and the section "Since the packet you were shown last";
  - regenerate `docs/protocol.md` and `docs/ir-reference.md`.
- **Acceptance:** tests: a capped interview's packet shows the banner; the diff between two stored briefs is exact (including a byte-identical entry reported as unchanged); `flow.briefDiff` is listed under reads; replaying `examples/notes` makes zero calls and produces zero diff.
- **IDE impact:** yes (RQ-52).
- **Depends on:** S7-R9. **Decision:** 0205 (new; extends 0172 and 0183).

#### BR-2 `flow.amend` and rounds inside a flow
- **Traces:** user stories 1–3 and 6–8; 0183 ("a correction is an answer"); P-A, P-B.
- **Evidence:** `flow.ts:162,373-397,604`; `delta.ts:47-57,134-186`; `change.ts:123`.
- **Fix:** as described in §3:
  - the act, recorded before any side effect;
  - `rounds[]` in the change record, and `transcriptOf` returning the last round;
  - `interviewDeltaRun` for rounds in both kinds of flow, with `limits.amendQuestions` (default as Q1 decides);
  - `mergeBrief` gains withdrawals, the `about` rule for earlier flows' entries, and accepts empty rounds;
  - `startDelta` completes a transcript that has no first turn;
  - the delta IR writer reads all the flow's transcripts;
  - refusals after `write` (exit 5) and for a stale packet;
  - `docs/sherpa.md` §§ on G1 and the interview updated.
- **Acceptance:** tests with the scripted provider:
  - correcting R-2 at G1: only R-2 changes, the old packet is refused as stale, G1 runs again and the confirmation is accepted;
  - `--continue` after a capped interview;
  - an amend at `brief / unblock`;
  - a withdrawal of an entry the flow added, and refusal of a withdrawal of an earlier flow's entry;
  - an earlier flow's entry changed without `about` is refused;
  - a contradiction asked within the round;
  - a refusal after `write`;
  - the S1-00 kill-mid-step harness at the act, at each round turn and at the merge;
  - the S2-01 one-approval-per-flow test extended to a flow with two rounds;
  - replay of an amended flow makes zero model calls.
- **IDE impact:** yes (RQ-52).
- **Depends on:** BR-1. **Decision:** 0205.

#### BR-3 Prompts and G0 for rounds
- **Traces:** G0 rules (changes to prompts gate on G0); 0172 cases.
- **Evidence:** `delta.ts:76` (the wording "as approved so far"); `prompts/interviewer-delta.md` and `prompts/brief-delta-writer.md` know nothing of amendments, withdrawals or contradictions.
- **Fix:**
  - the wording chosen by program;
  - the delta interviewer told to settle the amendment and to ask about any conflict;
  - the delta writer told to change only what the amendment and its answers settle, and to return `withdrawn`;
  - three new G0 cases of kind `delta`, scored by program: `notes-brief-amend-correct` (`stable`, `cites`, the named ID replaced), `notes-brief-amend-withdraw`, `notes-brief-amend-continue` (`stops`, `notSettled`);
  - the three 0172 cases re-run.
- **Acceptance:** stand-in G0 runs pass, good and bad. A real G0 run is accepted by the owner, in the same re-accept as S3-01's. Until then the interviewer role is blocked for real runs, as G0 already enforces.
- **IDE impact:** none.
- **Depends on:** BR-2. **Decision:** 0205; G0 acceptance by the owner.

## 6. Tests, G0, IDE

The tests and G0 cases are listed in BR-1 to BR-3. Every new test copies the sample. None signs or changes `examples/notes`, and none calls a real model.

**RQ-52** (engine items BR-1, BR-2):
- **IDE change:** the brief review becomes a document view, with turn chips on every entry (hover shows the turn). Each entry gets a **Correct…** action, which calls `flow.amend --about <id>`. The toolbar gets **Add to brief…** and **Continue interview**, beside the primary **Confirm brief**. After a round, an inline diff from `flow.briefDiff` tints changed entries "changed by T-23" and collapses unchanged ones. A cap cause box offers **Continue interview**. A round's questions arrive in the existing interview drawer.
- **Capability:** none (OD-30).
- **Acceptance:** a view-model test of the diff, and a live flow that reaches `done` after one amendment.

## 7. Owner questions

| # | Question | Recommended answer |
|---|---|---|
| Q1 | A round's question cap: its own limit, or the first interview's 20? | Its own, `limits.amendQuestions`, default **8**. It is visible in the packet, and the first cap is never reset. There is no limit on the number of rounds (OD-11); each round's cost shows in `flow.cost`. |
| Q2 | Should the brief's open questions be answerable at the first `g1 / confirm`, not only after G1 has failed? | **Yes**, in BR-2. Today they wait until G2 (`flow.ts:242`). Closing one re-stages the packet by program. |
| Q3 | When should BR-3's real G0 run happen? | **Together with S3-01's G0 re-accept**: one real run on the subscription. Until then, rounds work on recordings only. |
| Q4 | Ship a model-free `flow.correct` too? | **Not now.** Decide after S5-07 measures how many rounds end with no question asked. |
| Q5 | Schedule: `S3-00` after S7, or wait for Stream I? | **`S3-00`.** It changes the flow surface Stream I aligns with, and it shares S3-01's G0 run. Write 0205 when you decide. |
