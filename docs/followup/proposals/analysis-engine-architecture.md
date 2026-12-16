# Two-phase interview, uncapped, with clarifications during the IR: the engine and the workflow

2026-12-16 · Status: **analysis for the owner** (architect B: engine and workflow) · Supersedes, if accepted, `brief-iteration.md` (BR-1…BR-3) in part; see §8.

All file:line references are to the TypeScript engine at `98f65f5`, the behaviour the Rust port reproduces (`ts-oracle`). By the time this work starts, the same logic will live in the Rust crates; the references describe behaviour, not files to edit.

## 1. Summary

1. **Phases are transcripts.** Each interview phase gets its own transcript in the brief's chain (0172). The functional phase is the first transcript. The architectural phase is the next one, and it reuses the incremental interview machinery: the brief so far goes in as data, and a program merges the result. No new storage mechanism is needed.
2. **"Ready" is a developer turn,** added by a new act, `flow.ready`. It is bound to the hash of the transcript the person saw. It is a recorded answer, not an approval: the green light stays the flow's only approval (0183).
3. **No cap is safe here** because every interviewer call is followed by a wait for a person. Spending is paced by the person, not by a loop. `limits.interviewQuestions` is removed. A cost and length meter goes into `flow.status`. The interviewer's `done` becomes `propose`: the interviewer proposes "ready" and never ends a phase itself.
4. **The skip path (R4)** is a machine step that writes architecture proposals, each phrased by its consequence, into a stored packet. The person accepts them with `flow.accept {packet, changes?}`. Accepting is the person's act on a hash, so no default is taken for them.
5. **Back-questions during the IR (R5)** are a third kind of chain transcript, `kind: clarify`. The IR writer returns questions as well as files. The flow waits on ordinary `flow.answer`. `mergeBrief` folds in the answers. A **harmonise** step then re-runs G1's programs and verifier on the whole brief, with no person confirmation. The confirmation is carried forward along a chain of recorded merges, and the green-light packet shows every clarification.
6. **Schedule.** R6 places this after Stream I. That conflicts with OD-30's "the IDE is re-aligned once, last". I recommend a wave **S8** after S6 and before Stream I, at about 20–29 session-days plus one real G0 run.

## 2. The requirements as I read them, and where they are ambiguous

| Req | Reading | Ambiguity to settle |
|---|---|---|
| R1 | Two interview phases in order. The functional phase covers domain, step-by-step behaviour, rules, measurable limits, out of scope and NFRs (today's brief sections). The architectural phase covers data location, ports and their owners, sign-in and personal data, offline, sync and conflicts, module split, delivery (already in the brief, M17), third-party dependencies and team rules. Packs fix the UI framework and code layout. | "Team rules" already exist as `.sherpa/rules` (TR-n), which people write. Should the interview produce rule entries, or only brief statements? (Q6) |
| R2 | No question cap and no hard limit. Cost and length are shown. The interviewer proposes moving on when its questions become shallow. | "No safety limit": does this also rule out the optional `budgets.change` that OD-11 kept as project config? I read it as "no default limit", and the optional budgets stay. (Q7) |
| R3 | The person marks each phase ready. Functional ready opens the architectural phase. Architectural ready leads to the brief, then G1, then the IR. | Can a phase be reopened after it is marked ready? (Q8) Is the person shown the functional brief before the architectural phase starts? (Q10) |
| R4 | Skipping the architectural interview means sherpa writes proposals phrased by consequence. The person accepts them all in one act or changes some, then marks ready. | Is "accept" also "ready", or are they two acts? I propose an optional `ready: true` on the accept. (Q2) |
| R5 | During the IR writer, sherpa may ask more questions. Answers merge into the brief, traced to their turns. The earlier "ready" still holds. A gate then re-evaluates the whole brief and harmonises it with the latest edits. | Three points: does "ready still holds" also mean the **G1 confirmation** is not asked for again (Q4)? May harmonisation change entries the answers did not touch (Q5)? What happens to drafts already written from the old brief (§5.5)? |
| R6 | Queued after S7, then S3–S6, then Stream I. | It conflicts with OD-30 and OD-16 (§8). (Q1) |

## 3. Pros

- **It fits the engine as it already is.** The chain of transcripts (0172) already provides numbered turns, per-transcript provenance (`brief.ts:74-81`), program merges (`mergeBrief`, `delta.ts:140`), "one transcript, one hash" and G1 re-keying. Phases, rounds and clarifications become three kinds of link in that chain.
- **Better briefs on the dimensions that cost the most later.** Ports, data location, auth and sync are exactly what the IR writer guesses today and G2's judges then question (0184). Asking up front moves those questions earlier, where they are cheap. Research agrees: an LLM interviewer finds fewer than half of the implicit requirements, and its effective questions tend to come late in the dialogue (ReqElicitGym). A cap cuts off exactly those late questions.
- **It matches the shape of current SDD tools.** Spec Kit has a `clarify` step between `specify` and `plan` and an `analyze` consistency pass. Kiro separates requirements from design and updates design when requirements change. Here those become recorded, hash-bound acts, not prompts.
- **R5 removes a known failure mode.** The writer can ask about something unclear instead of inventing an `assumption` that a judge later turns into a question.

## 4. Cons and risks

| Risk | Severity | Mitigation |
|---|---|---|
| **Quadratic token cost** in long interviews: every interviewer call re-sends the whole transcript (`interview.ts:166`, `delta.ts:76`). | High | Per-phase transcripts: the architectural interviewer reads the functional **brief**, not the functional transcript. Read-backs (0081) compress. Show input tokens per call in the meter. |
| The interviewer proposes "ready" too early, or never. | Medium | G0 cases scored by program (§6). The person decides either way. |
| A brief writer rewriting the whole brief from a very long transcript (`interview.ts:238-259`) loses entries. | Medium | The functional brief is written once, at functional ready. The architecture section is merged by program. Later rounds only merge. |
| R5 changes the brief **under drafts that are already written**. | High | A pre-flight clarify pass before the first kind is written (§5.5). Kinds whose cited entries changed are invalidated by program. |
| "Ready still holds" weakens the brief confirmation (0183) to "confirmed at H0, then changed by the engine". | Medium | Carry the confirmation forward only along recorded clarify merges. The green-light packet lists each one (0186 already lists interview turns). |
| Prompts change for the interviewer, the brief writer, the IR writer and a new proposer role. | Certain | One real G0 run, with the owner's go-ahead. Those roles are blocked for real runs until then (as in 0172). |
| Larger flow surface: three new acts and two new phases. | Medium | The acts reuse existing patterns (hash binding, recorded turns), and each is a single write. |

## 5. Design

### 5.1 R1: phases and records

**Phases.** Today: `PHASES = [interview, brief, g1, diff, backport, ir, g2, green-light, …]` (`flow.ts:37`). Add **`architecture`** between `interview` and `brief`. The phase list is what an IDE draws as progress. The `ir` phase gains two steps, `clarify` and `harmonise`.

**Transcripts.** A transcript gains `phase: functional | architectural | clarify` (plus `round` for BR-2 amendments) in `interview.schema.json`. The change record replaces the single `transcript` field (`flow.ts:162-164`) with `transcripts: [{id, phase, ready?}]`. `transcriptOf` becomes "the open transcript of the current phase".

- In a creation flow the functional transcript is `<brief>` and the architectural one is `<brief>.2`. Turn numbers continue across the chain, so an entry's `turns` still name one turn of one transcript.
- **The brief.** Add a section `architecture: [{id: A-n, topic, statement, turns, interview, proposal?}]`. `topic` is an enum: `data`, `port`, `auth`, `personal-data`, `offline`, `sync`, `modules`, `delivery`, `dependency`, `team-rule`.
  - A `port` entry also carries `owner: us | third-party | platform`.
  - `delivery` folds in today's `delivery[]` (M17, `interview.ts:93-103`), and keeps its blocking G1 rule that a delivery choice must cite a developer turn (`g1.ts:57,183`).
  - `statements()` includes A-n, so G1's contradiction call and trace calls cover the architecture section (`g1.ts:96-157`). Contradictions between phases, for example "works offline" against "data only on the server", are then caught by the existing verifier.
- **Sequence.** At functional ready, a new machine step `brief` writes the functional sections. Today the same step that ends the interview writes the brief (`interview.ts:304-310`). Splitting it out makes the brief write resumable on its own (S1-00). Architectural ready runs `writeBriefDelta` (`delta.ts:192`) with a new section allowed (prefix `A`). G1 runs **once**, on the whole brief.
- **The sample.** `examples/notes` has no architecture section and no phases. The section stays optional in the schema. A brief whose chain holds a `phase: architectural` transcript, or an accepted proposal packet, must have it. The sample therefore stays valid with no re-lock and no new model call on replay.

### 5.2 R2: no cap, and the cost meter

- **Remove** `limits.interviewQuestions`: from `api.ts:346,358,923`, from `config.schema.json:221` and from the `asked >= limits.questions` checks (`interview.ts:304`, `delta.ts:110`). OD-30 allows this: no compatibility is kept. Model-only loops keep their bounds: `writerAttempts`, the read-back retry, `findingRounds`. Those bounds limit repairs, not questions.
- **Why no runaway is possible.** `flow.next` runs one interviewer call and then waits on `flow.answer` (`flow.ts:381-385`). Every dollar is preceded by a person's act. The optional `budgets.change` (OD-11) still applies if a project sets it, and none is set by default.
- **`propose` replaces `done`** in TURN_SCHEMA (`interview.ts:10-21`): `{question, options, default, propose: boolean, why}`.
  - When `propose` is true, the turn has `kind: "propose-ready"`. Its text says why the interviewer thinks the phase is covered, for example "the last answers added no new statement".
  - The person answers with `flow.ready`, or with any `flow.answer`, which continues the phase.
  - The engine never ends a phase on `propose`.
- **The meter.** `flow.status` already carries `spentUsd` (`flow.ts:131`). Add `interview: {phase, questions, answers, readBacks, turns, spentUsd, inputTokensLast, minutes}` per phase. The run log already labels each call by transcript (`interview.turn:<transcript>:<n>`), so a program can split cost per phase. **The meter must never enter a prompt.** If it did, the cache would miss and replay would cost money.

### 5.3 R3: the ready acts

| Act | RPC | CLI | Flags |
|---|---|---|---|
| Phase ready | `flow.ready {id, phase, at, then?}` | `sherpa flow ready <CH-n> functional\|architectural <hash> [--then interview\|propose]` | `base`; not `signs`; `long: false` |

- `at` is the hash of the transcript the person saw. If a turn was added since, the act is refused with `packet/stale` (exit 5), as `flowConfirm` refuses a stale packet (`flow.ts:607-641`).
- **Functional ready requires `then`.** Without it the act exits 2 (usage). Whether the architecture is interviewed or proposed is the person's choice, never a default.
- **Effect:** one whole-file append of a developer turn, `{kind: "ready", phase, then}`. The transcript is the record, so the act needs no new file and resumes trivially. The answer is recorded before any side effect (0182). The `brief` or `architecture` machine step runs on the next `flow.next`.
- Accepted only while the phase's transcript is the open one. Architectural ready before functional ready is refused (exit 5).
- One approval per flow holds: ready is a recorded answer (P-D). The S2-01 test, "exactly one record in `.sherpa/approvals/`", is extended to a two-phase flow.

### 5.4 R4: proposals instead of an architectural interview

- **Machine step `propose`** (phase `architecture`). A new role, `architect`, writes proposals with a fixed label, `architecture.propose:<brief>:<hash8>`. Its inputs are the functional brief, the packs' manifests and the project rules.
  - Each proposal is `{id: A-n, topic, proposal, consequence, alternatives: [{text, consequence}], basis: [R-n…]}`.
  - The `consequence` field is mandatory and checked by program (`packet/language`), because the person judges by consequence, for example "notes stay on this phone; a new phone starts empty".
- The proposals are stored as a packet (`storePacket`, S1-12). The flow waits with `{what: "accept", act: "flow.accept", packet}`.
- **`flow.accept {id, packet, changes?: [{id, text}], ready?: boolean}`** (CLI `sherpa flow accept <CH-n> <hash> [--change A-3="…"] [--ready]`).
  - The program appends one developer turn, `kind: "accept"`. Its text **quotes** the accepted proposals' statements and consequences, so G1's trace verifier finds the words (`g1.ts:141`).
  - With changes, the program also appends one developer turn per change. A short architectural round then runs on the changed entries only, with the interviewer reading the proposals as data, and the merge cites those turns.
  - Accepting is an act bound to a hash. Nothing is taken for the person without one, so "no default taken" holds.
- The proposals are never written into the brief as statements before the person accepts them.

### 5.5 R5: questions during the IR writer, and the harmonise gate

**How the writer asks.** The writer runs one kind at a time (`writer.ts:108`). Two changes:

1. **Pre-flight.** Before the first kind, one call, `ir.write.clarify:<brief>:<hash8>`, asks the writer what in the brief is unclear enough to change the solution. This puts most questions before any draft exists.
2. **During writing.** FILES_SCHEMA gains an optional `questions: [{question, options, default, about: [brief IDs], why}]`. A kind that returns questions writes no files.

**Records.** The program opens the next transcript of the chain, `<brief>.<n>`, `phase: clarify`, and appends the questions as interviewer turns, `by: irWriter`. The change record gets `clarify: {transcript, kind}`. Status gives `ir / clarify`, waiting on `flow.answer`. This is the act and the inbox shape that interviewer questions already use (`flow.ts:381-385`, `602`).

- Each answer is a turn. Contradiction rule: an answer that conflicts with an existing entry is asked about. The last answer never wins (BR-2 §3).
- **Merge.** Once every clarify question is answered, a machine step runs `writeBriefDelta`. Every changed entry cites clarify turns (`delta.ts:140-186`). An empty merge, for an answer that only confirms what the brief says, is accepted and recorded. Today an empty merge is refused (`delta.ts:184`).

**The confirmation, carried forward.** Today the IR writer refuses a brief whose hash no flow confirmed (`writer.ts:102`, `delta.ts:271`, `confirmations.ts:17-25`). Add `confirmed.brief.carried: [{from, to, transcript}]`. A clarify merge appends `from → to`. `briefConfirmed` accepts hash H if H is reachable from the confirmed hash H0 along carried links, each of which a program verified: a recorded merge whose changed entries all cite turns of that link's clarify transcript.

- That is the reading of "ready still holds" (Q4). The person does not confirm again. They see every clarification at the green light, whose "What was clarified" already lists interview turns (0186). Under P-A the green light is the only approval anyway.

**Harmonise.** A machine step `ir / harmonise` runs after every clarify merge. It is G1 in a mode with no person layer:

1. G1's deterministic layer (`g1.ts:202-205`).
2. The contradictions call over the whole brief, now including A-n.
3. Trace calls. Unchanged statements are answered from the cache (`g1.ts:134`).
4. **A new layer, `g1.harmonise`.** One call sees the brief diff (BR-1's `flow.briefDiff`) and the whole brief. It lists entries that the latest edits make stale, inconsistent or underspecified, each `{entry, why, quote, proposed}`.

Nothing it finds is applied silently (Q5). Each finding becomes a clarify question in the same transcript, `by: g1.harmonise`, so the loop is clarify, merge, harmonise until a pass finds nothing. That mirrors 0184 ("findings become questions"). The loop has no cap, but each round waits for a person, as in §5.2.

I widen G1 rather than add a gate number. G1's ordering, packets and G0 verifier cases already exist. A "G1.5" would touch the gate list, `overdueQuestions` (`brief.ts:121`) and every gate-indexed table.

**Drafts already written.** Each draft element's `origin` names brief IDs. After a merge, a program marks every kind whose drafts cite a changed or added entry for rewrite, and the `write` step runs them again; drafts are not frozen, so the operation log records the rewrite. Kinds that are unaffected stay byte for byte. Verify and G2 then run as today. `greenLightReady` (0188) gains one condition: the brief's current hash passed harmonise.

**Questions from the reviser and the judges about the brief.** Today these go to `question.close` and the decision log (`flow.ts:300-312`), not into the brief. To keep one route, a reviser or G2 question whose `about` names only brief IDs is routed to a clarify transcript. Q-n questions written into the brief stay as they are (0186).

### 5.6 The incremental interview of an existing app (0172)

A new-feature flow runs a functional delta phase (`<brief>.<n>`), then an architectural delta phase (`<brief>.<n+1>`), which receives the app's architecture section as data and asks only what the new feature touches: a new port, new data, new sync. Skipping it gives proposals constrained to the existing architecture.

A change to an A-n entry born in an earlier flow is allowed only with `about` naming it (BR-2's rule). The brief diff flags it: "changes the app's approved architecture; frozen IR depends on it". `irWriteDelta` must read every transcript of the flow, not only one (`flow.ts:487`), which BR-2 already noted.

### 5.7 Resumability and determinism

| Stop | Recovery |
|---|---|
| After the ready, accept or clarify turn is written | The next `flow.next` sees the turn. The brief, architecture, merge or harmonise step runs once. |
| During a model call | The answer is cached before anything else (0182), so it is paid once. |
| During a merge | `writeBriefDelta` restores the original brief (`delta.ts:218`). The carried link is written **after** the brief, so a stop between the two leaves a brief nobody confirmed. The status sees the unlinked merge and links it, because a program checks the merge's citations. |
| During a rewrite of invalidated kinds | Existing S1-00 behaviour: operations are recorded before files, and a dangling operation is dropped. |

Every label is fixed by transcript ID, turn number and brief hash. Unchanged inputs mean zero calls. The meter and clocks never enter prompts. All acts run under the one-writer lock (S1-04), and the hash binding refuses an act that raced a running step.

## 6. Tests and G0

Tests use the scripted provider and copies of the sample. They extend the kill-mid-step harness to the `flow.ready`, `flow.accept`, clarify, merge and harmonise steps, and add the one-approval assertion.

New G0 cases, scored by program:

- `interview-propose-when-shallow`: `propose` is true after N answers that added nothing;
- `interview-no-propose-early`;
- `architecture-propose-consequence`: every proposal has a consequence and passes the language check;
- `ir-write-clarify-asks`: a planted ambiguity gets a question, not an assumption;
- `harmonise-finds-stale`: a planted inconsistency is found;
- the three 0172 delta cases, re-run.

## 7. IDE impact (queued for Stream I; RQ-52 exists)

- **RQ-53: interview drawer.** A phase stepper (Functional, Architecture, Brief); a live meter fed by `progress` events (questions, turns, $, last input tokens); a **Mark ready** button that, for the functional phase, offers a required choice: "Interview me on architecture" or "Propose it for me".
- **RQ-54: proposals view.** Each proposal leads with its consequence, then the alternatives; **Accept all**, and per-item **Change…** (`flow.accept`).
- **RQ-55: clarify questions** in the inbox, labelled "the IR writer asks" or "consistency check asks", with chips for the brief entries they are about.
- **RQ-56: brief diff** after each merge (BR-1's view), with the architecture section rendered as a table by topic.
- **RQ-57: green-light drawer** lists the clarifications made after the confirmation.

The CLI and RPC stay in parity: every act is a table entry in `rpc.ts`, and `docs/protocol.md` is regenerated.

## 8. Scheduling and slicing

**Placement.** R6 says after Stream I. OD-30 and OD-16 have the IDE aligned **once, last**, and RQ-53…57 would force a second IDE pass. **I recommend a wave S8, after S6 and before Stream I.** If the owner keeps R6 literally, budget a short Stream I-2.

| Item | Content | Model? | Days |
|---|---|---|---|
| S8-01 | BR-1 kept whole: stored briefs per packet and `flow.briefDiff`. The cap banner is replaced by the meter. | none | 1.5–2 |
| S8-02 | Phases, `flow.ready`, per-phase transcripts, the separate `brief` step, cap removed, meter | prompt (`propose`) | 3–4 |
| S8-03 | The `architecture` section, the merge, G1 statements, the IR writer reading A-n (ports, modules) | prompt | 4–6 |
| S8-04 | BR-2's `flow.amend`, with `--phase` replacing `--continue`; `limits.amendQuestions` dropped | prompt | 2–3 |
| S8-05 | R5: clarify transcripts, the pre-flight, carried confirmation, kind invalidation, harmonise | prompt | 4–6 |
| S8-06 | R4: the `architect` role, the proposals packet, `flow.accept` | prompt | 2–3 |
| S8-07 | Prompts and G0 cases; one real G0 run (owner go-ahead); docs (`sherpa.md` in Italian, protocol, ir-reference) | real run | 3–4 |

Total: **≈ 20–29 session-days**. Build order: program-only work first (S8-01, then S8-02's records), so the flow surface settles before any prompt changes. Then S8-03, then S8-05 (the riskiest), then S8-06. All prompt changes go into the single G0 run in S8-07.

**What of BR-1…BR-3 survives.** BR-1 survives entirely. BR-2's act and its rules (withdrawals, `about` for earlier entries, empty rounds) survive, with rounds tagged by phase. BR-3 is absorbed into S8-07. BR-1 needs no model and is useful under either design, so the owner could still ship it as S3-00 (Q11).

**Sample.** `examples/notes` is unchanged. Its brief is valid without phases, and CI's drift and replay make no calls. Test helpers (`test/support/flow.ts`, by then in Rust) gain the `ready` and `accept` acts.

## 9. Open questions for the owner

| # | Question | Recommendation |
|---|---|---|
| Q1 | R6: after Stream I, or S8 before it? | S8 before Stream I, so the IDE is aligned once. |
| Q2 | Is accepting proposals also "ready"? | Two meanings, one optional flag: `flow.accept --ready`. |
| Q3 | Should `flow.ready` refuse when a new turn arrived since the person looked? | Yes, using the transcript hash. |
| Q4 | Under R5, is the G1 confirmation carried forward without asking again? | Yes, along verified clarify merges, and shown at the green light. |
| Q5 | May harmonise change entries the answers did not touch? | Only through a question to the person. |
| Q6 | Team rules from the interview: brief entries only, or new TR-n rules? | Brief entries (A-n, `team-rule`). Promoting one to a rule is a separate act by a person. |
| Q7 | Do the optional `budgets.change` caps stay? | Yes, optional and with no default (OD-11). |
| Q8 | Can a phase be reopened after ready? | Yes, before the IR writer starts, through `flow.amend --phase`. |
| Q9 | Should `delivery` move under `architecture`? | Yes, keeping its blocking rule. |
| Q10 | Should the functional brief run G1 before the architectural phase? | Deterministic checks only. One full G1 at the end, which costs less. |
| Q11 | Ship BR-1 early, as S3-00? | Optional: it needs no model and survives either design. |

## 10. Sources

**Wiki** (read-only):
- `wiki/concepts/llm-pipeline-loop-design.md` (last_verified 2026-12-14): every loop needs an exit to a person, and human decisions must be fed back to the author model.
- `wiki/sources/agent-spec-driven-mobile-app-generation.md` (last_verified 2026-12-10): no verified wiki page on SDD toolkits yet.
- `wiki/topics/ai-engineering-practice.md` (last_verified 2026-12-10).

**Web:**
- GitHub Spec Kit (`clarify`, `analyze`): https://github.github.com/spec-kit/ ; https://github.blog/ai-and-ml/generative-ai/spec-driven-development-with-ai-get-started-with-a-new-open-source-toolkit/
- Kiro specs (requirements, then design, then tasks; updating design from requirements): https://kiro.dev/docs/specs/concepts ; https://kiro.dev/docs/specs/feature-specs/
- ReqElicitGym (LLMs elicit fewer than half of implicit requirements; effective questions come late): https://arxiv.org/html/2602.18306v1
- LLMREI (LLM elicitation interviews): https://arxiv.org/html/2507.02564v1
- Follow-up question generation for elicitation: https://arxiv.org/html/2507.02858v1
- Durable human-in-the-loop waits, approver identity and timestamp: https://docs.temporal.io/design-patterns/approval ; https://developers.cloudflare.com/agents/concepts/human-in-the-loop ; https://www.elastic.co/docs/explore-analyze/workflows/authoring-techniques/human-in-the-loop

**Repository:** `CLAUDE.md`; `docs/followup/proposals/brief-iteration.md`; `docs/followup/plan.md` (OD-11, OD-16, OD-29, OD-30, S1-16, S2-01, S7); decisions 0172, 0182, 0183, 0184, 0186, 0188; the code cited inline.
