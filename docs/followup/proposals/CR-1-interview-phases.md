# CR-1: Two-phase interview, readiness, and clarification during the IR

2026-12-16 · Status: **Owner's answers recorded 2026-12-16** (§12.1) · Supersedes `docs/followup/proposals/brief-iteration.md` (BR-1…BR-3); §10 says what of it survives. · Inputs: the owner's requirements R1–R6 and answers; architect A (`analysis-llm-architecture.md`, LLM design and evaluation); architect B (`analysis-engine-architecture.md`, engine and workflow). Code references are to the TypeScript engine at `563db56` (the `ts-oracle` behaviour). The work is built in Rust, in the modules that port these files (plan §5.4).

## 1. Decision summary

- **Two phases, two links.** The interview has a functional phase, then an architectural one. Each phase is its own transcript in the brief's chain (0172). UI framework and code structure are never asked about: the architecture interviewer receives the packs' vocabulary as data, and a program refuses any question outside it.
- **No cap of any kind.** `limits.interviewQuestions` (default 20, `api.ts:346`; checked at `interview.ts:304` and `delta.ts:110`) is deleted. Nothing replaces it: there is no cap per phase, amendment, clarification or harmonisation pass. Every interviewer call is followed by a wait for the person, so the person sets the pace of spending.
- **A meter, not a limit.** `flow.status` shows, per phase, the questions, answers, turns, minutes, tokens and cost at the config's prices (notional on the subscription). The meter never enters a prompt.
- **sherpa proposes moving on, the person decides.** A program rule detects shallow questions from labels the interviewer returns with every question. The proposal is a banner beside the next question. It never ends a phase.
- **Ready is bound to what the person saw.** `flow.review` stages the brief so far as a phase packet, and `flow.ready` is given on that packet. At functional ready the person must choose how the architecture is settled: interviewed, or proposed. **Architectural ready is the brief confirmation of 0183**, so `flow.confirm` is no longer used for the brief.
- **Non-experts get proposals.** With `--then propose`, sherpa writes one proposal per architecture topic, phrased by its consequence, with alternatives and downsides. `flow.accept` takes them in one act, or changes some. High-risk proposals must be named in that act. Nothing proposed enters the brief without the act.
- **Corrections survive from BR-2.** `flow.amend` becomes a developer turn in the open phase, or a new link after ready.
- **The IR writer can ask.** A pre-flight call asks before any draft exists, and a kind may return questions instead of files. Answers form a clarify link of the chain, merged by program. The earlier ready holds along that verified chain.
- **Harmonisation.** After every clarification merge, a harmonise pass of G1 re-checks the whole brief: programs, the contradictions verifier and a new cross-reference verifier. Every finding becomes a question; nothing is rewritten silently. Drafts that cite changed entries are rewritten by program.
- **Cost and placement.** About 27–34 session-days, plus one real G0 run. R6 queues the work after Stream I. I recommend a wave S8 just before Stream I, so the IDE is aligned once (OD-30). This is owner question OQ-1.

## 2. The workflow after the CR

A creation flow, from `flow.start {mode: create, request}`:

1. **Functional interview.** The request is the first turn of `<brief>.interview.yaml`, with `kind: functional`. Each `flow.next` asks one question, and the flow waits on `flow.answer`. Read-backs work as in 0081.
2. **Proposal to move on.** When the shallow-question rule (§5) holds, the waiting payload carries `propose: {phase, why}` beside the next question.
3. **Review.** At any time, the person may run `flow.review <CH> functional`. The next machine step does three things:
   - the brief writer writes the functional sections from the whole transcript;
   - G1 runs on them;
   - the phase packet is staged: the brief, G1's result, the topic map, the meter, and the changes since the last packet.
4. **Continue or ready.** Any answer or amendment continues the phase and makes the packet stale. `flow.ready <CH> functional <packet> --then interview|propose` closes the phase.
5. **Architecture**, settled one of two ways:
   - an interview on `<brief>.2.interview.yaml` (`kind: architecture`), running steps 1–3 again, where the review merges the A-n section by program;
   - or proposals: a machine step writes the proposals packet, the person runs `flow.accept`, any item the person changed is interviewed, then review.
6. **Ready is the confirmation.** `flow.ready <CH> architecture <packet>` records `confirmed.brief` with the brief's hash. Topics nobody settled are open questions, shown in the packet the person confirmed.
7. **Pre-flight clarification.** The IR writer reads the confirmed brief and returns questions only. If there are any, a clarify link opens and the flow waits on `flow.answer`.
8. **Merge and harmonise.** A program merges the answers. G1 in harmonise mode re-checks the whole brief, and its findings come back as questions in the same link. When a pass is clean, the confirmation is carried to the new hash.
9. **Write.** One kind at a time, as today (`writer.ts:108`). A kind may return questions instead of files; the flow then goes back to steps 7–8. Kinds already drafted that cite a changed entry are rewritten.
10. **Verify, G2 and the green light** are unchanged (0184, 0186, 0188), with one more readiness condition: the brief's current hash passed harmonise. "What was clarified" lists every clarification made since ready.

| Phase | Step | Who | Act or labelled call | Exit while waiting |
|---|---|---|---|---|
| interview | interview / answer | machine, then person | `interview.turn:<t>:<n>`; `flow.answer` | 3 |
| interview | review → ready | person, machine, person | `flow.review`; brief write and G1; `flow.ready functional … --then` | 3 |
| architecture | interview / answer / review | as above | `interview.arch.turn:<t>:<n>`; `flow.answer`; `flow.review` | 3 |
| architecture | propose → accept | machine, then person | `architecture.propose:<brief>:<hash8>`; `flow.accept` | 3 |
| architecture | ready | person | `flow.ready architecture <packet>` (the confirmation) | 3 |
| ir | clarify | machine, then person | `ir.write.clarify:<brief>:<hash8>`; `flow.answer` | 3 |
| ir | merge, harmonise | machine | `interview.delta.brief:…`; `g1.*`; `g1.harmonise:…` | 0 |
| ir | write | machine | `ir.write:…`, per kind | 0 |
| g2 … done | unchanged | | | |

An act on a stale packet, or in the wrong state, is refused with exit 5. A functional ready without `--then` is a usage error, exit 2.

## 3. Changes

**Invariants that hold for every change below:**
- **One approval per flow (P-A).** Every new act is a recorded answer bound to a hash (P-D). The S2-01 "exactly one record in `.sherpa/approvals/`" test is extended to every new path.
- **No default is taken for a person.**
- **Only the engine writes the brief and the IR.**
- **Determinism.** Labels are fixed from the transcript ID, the turn number and the brief's hash. Unchanged inputs mean zero model calls, and `examples/notes` replays with zero calls.
- **Resumability.** The act's turn is written first (0182), and every new step joins the S1-00 kill-mid-step harness.
- **One writer.** S1-04's lock applies, and hash binding refuses an act that raced a running step.

**CR-1.1 Phases are links of the brief's chain.**
- **What:**
  - A transcript header gains `kind: functional | architecture | clarify | amendment`.
  - The change record's single `transcript` (`flow.ts:162`) becomes `transcripts: [{id, kind, ready?}]`, and `transcriptOf` returns the open link.
  - In a creation flow, `<brief>` is the functional link and `<brief>.2` the architecture link. Turn numbers continue through the chain, so `turns` citations and `briefCovers` keep working.
- **Why:** I decided for B, against A's `phase` field on each turn, for three reasons:
  - the engine already binds hashes, provenance (`brief.interviews`) and merges per transcript (0172);
  - ready needs a hash of exactly what one phase said;
  - the architecture interviewer should read the functional **brief**, not the functional transcript, which A also recommends and which a separate link gives at no cost.
  A's per-turn `topic` label is kept (CR-1.4); it is a separate concern.
- **Areas:** `spec/interview.ts`, `spec/delta.ts`, `flow/flow.ts`, `schemas/interview.schema.json`, the change record.

**CR-1.2 No cap, and a meter.**
- **What:**
  - Delete `limits.interviewQuestions`, its config-schema entry and both `asked >= limits.questions` checks.
  - TURN_SCHEMA's `done` gives way to the labels of CR-1.4. The engine never ends a phase on the model's word.
  - `flow.status` gains, per phase, `interview: [{phase, questions, answers, readBacks, turns, minutes, inputTokensLast, inputTokens, outputTokens, spentUsd}]`. A program computes these from the run log, whose labels already name the transcript. `progress` events carry the same fields.
  - The model-only repair bounds stay: `writerAttempts`, the read-back retry and the finding rounds. Each ends in a wait for a person, not in a stop (OQ-3).
  - The optional `budgets.change` (OD-11) is removed (OQ-3). Its removal is done earlier, in S5-07 (§11.1).
- **Why:** R2. The meter must never reach a prompt, for two reasons: replay, and the fact that a visible budget makes models stop early and write hand-off notes nobody reads ([[unhobbling-agent-harnesses]]).
- **Areas:** `api.ts`, `config.schema.json`, flow status, progress events.

**CR-1.3 Review and ready.**
- **`flow.review {id, phase}`** appends a developer turn, `kind: review`. The next machine step then:
  - **in the functional phase**, writes the functional sections from the whole functional link. `writeBrief` is split out of `interview()` (`interview.ts:309`), so it resumes on its own;
  - **in the architecture phase**, has the delta writer return the A-n section, which `mergeBrief` merges;
  - runs G1 (programs, contradictions, traces) on the brief as it is. Unchanged statements are answered from the cache (`g1.ts:134`);
  - stages a packet (S1-12) holding the brief's text, G1's result, the topic map, the meter, and BR-1's diff since the last packet.
- **`flow.ready {id, phase, packet, then?}`:**
  - `then` is required for the functional phase: `interview` or `propose`, plus `unchanged` in an incremental flow (CR-1.9). Without it the act exits 2.
  - A stale packet is refused with `packet/stale`, exit 5.
  - Architectural ready writes `confirmed.brief` exactly as `flow.confirm` did. `flow.confirm` is kept for the scenarios only.
- **Why**, decided for A against B:
  - Two acts on the same content invite rubber-stamping, and R3 says that architectural ready lets sherpa proceed.
  - Ready is bound to the brief packet, not to the transcript hash B proposed, because under 0183 the person confirms what will be built from.
  - Functional ready runs full G1, not B's programs-only check. The trace calls it pays are cached for the final G1, so errors show before the person invests in the architecture, at almost no extra cost.
- **Areas:** `flow.ts` (acts, status), `gates/g1.ts`, `gates/confirmations.ts`, packets, the `rpc.ts` table, `docs/protocol.md`.

**CR-1.4 The architecture section and its interviewer.**
- **What:**
  - **The brief section.** The brief gains `architecture: [{id: A-n, topic, statement, consequence, turns, interview, owner?}]`:
    - `topic` is one of `data`, `port`, `auth`, `personal-data`, `offline`, `sync`, `modules`, `delivery`, `dependency`, `team-rule`;
    - `owner` (`us | third-party | platform`) is set on `port` entries;
    - today's `delivery[]` (M17) folds in, keeping its blocking rule that a delivery choice cites a developer turn (`g1.ts:57,183`);
    - `statements()` includes the A-n entries, so G1's contradictions call covers both phases.
  - **The interviewer.** `interviewer-architecture.md` and `interviewer-functional.md` share a base prompt. The architecture interviewer receives, as quoted data:
    - the functional brief;
    - the architecture link;
    - the project rules;
    - the packs' vocabulary: port kinds, storage kinds, module forms and delivery forms.
  - **Topic labels.** Every interviewer turn carries `topic`, from the phase's closed list, and `settled: [{topic, kind: new | refined | restated | none}]`. A program refuses a turn whose topic is outside the list and sends it back.
  - **Team rules** become A-n entries. Promoting one to a TR-n rule is a separate act, outside this CR.
  - **The sample.** `architecture` stays optional in the schema, so `examples/notes` stays valid with no re-lock. A brief whose chain holds an architecture link must have the section.
- **Areas:** `schemas/brief.schema.json`, `spec/brief.ts`, `spec/delta.ts` (SECTIONS gains `architecture`), `gates/g1.ts`, prompts, the packs' manifests (read only).

**CR-1.5 Proposals and accept** (R4; the rules are in §7).
- **The step.** A machine step, `propose`, under a new role, `architect` (tier `top`, P-F), labelled `architecture.propose:<brief>:<hash8>`. Its input is the functional brief, the packs' vocabulary, the project rules and the A-n entries already settled.
- **Partial interviews.** During an architecture interview, `flow.propose {id}` asks for proposals on the topics not yet settled. A person who began the interview can therefore hand the rest to sherpa.
- **The output**, per topic: `{id: P-n, topic, drivenBy: [R-n…], options: [{text, consequence, downside}], proposed, why, highRisk}`. It is stored as a packet.
- **`flow.accept {id, packet, accept: "all" | [P-n…], change?: [{id, option | text}]}`:**
  - It writes one developer turn, `kind: accept`, that quotes each accepted option's text and consequence, so G1's trace verifier finds the words in a developer turn.
  - It writes one more turn per change, and each changed item is interviewed (zero or more questions).
  - High-risk proposals must be listed by ID: `accept: all` covers only the others (OQ-4).
- **Why** (B's design): A's separate `accepted` source is refused, because it would need a second provenance path through G1.

**CR-1.6 Amendments (BR-2, reshaped).**
- **What:** `flow.amend {id, packet?, text, about?: [IDs]}`. Its effect depends on where the flow is:
  - **While a phase link is open**, it appends a developer turn, `kind: amendment`, to that link. The review packet goes stale and the interviewer continues. The merge may change an entry of an earlier phase only if `about` names it.
  - **After architectural ready and before `write` starts**, it opens an `amendment` link. The flow returns to review, and a new ready is needed, because the person is changing what they confirmed.
  - **Once `write` has started**, it is refused (exit 5). From then on, the brief changes only when sherpa asks (CR-1.7). Otherwise the person revises the IR or starts a new flow.
- **Kept from BR-2:**
  - withdrawals of entries born in this flow, kept in a `withdrawn` list so IDs are never reused;
  - the `about` rule for entries of earlier flows;
  - empty merges accepted for amendment and clarify links (today they are refused, `delta.ts:184`);
  - the contradiction asked within the link;
  - the repair of a link that has no first turn;
  - the stale-packet refusal.
- **Removed:** `--continue` is gone. With no cap, continuing is simply answering.

**CR-1.7 Clarification during the IR.** See §6.

**CR-1.8 The harmonisation pass of G1.** See §6.

**CR-1.9 Incremental flows.**
- **Two links.** A new-feature flow (0172) runs both phases, as `<brief>.n` (functional) and `<brief>.n+1` (architecture). The architecture interviewer reads the app's A-n entries as data and asks only about what the feature touches.
- **`--then unchanged`.** At functional ready the person may say that the feature changes no architecture. The choice is recorded as a turn. If the IR writer later needs a new port or new data, it asks (CR-1.7).
- **Earlier entries.** Changing an A-n entry of an earlier flow needs `about`. The diff flags it as "changes approved architecture that frozen IR depends on".
- **The delta IR writer.** `irWriteDelta` reads the IDs changed by every link of the flow, not by one (`flow.ts:487`).

**CR-1.10 Prompts, G0 and docs.** The evaluation is in §8. The docs:
- `docs/sherpa.md` (Italian), its sections on the interview and G1;
- `README.md`;
- `docs/protocol.md`, regenerated;
- a decision, numbered when CR-1 starts (0205 is taken by S7-R3).

## 4. Acts at a glance

Every act is a table entry in `rpc.ts`, with `base` set and `signs` not set. None is `long`.

| Act | CLI | When | Writes first | Exit |
|---|---|---|---|---|
| `flow.review {id, phase}` | `sherpa flow review <CH> <phase>` | phase link open | turn `kind: review` | 0; 3 once the packet is staged |
| `flow.ready {id, phase, packet, then?}` | `sherpa flow ready <CH> <phase> <hash> [--then interview\|propose\|unchanged]` | packet staged | turn `kind: ready`; `confirmed.brief` for architecture | 3, or 0 when a machine step follows; 2 without `--then`; 5 if stale |
| `flow.propose {id}` | `sherpa flow propose <CH>` | architecture link open | turn `kind: propose` | 0 |
| `flow.accept {id, packet, accept, change?}` | `sherpa flow accept <CH> <hash> [--all\|--accept P-1,P-4] [--change P-3="…"]` | proposals packet staged | turn(s) `kind: accept` / `change` | 3; 5 if stale or a high-risk ID is missing |
| `flow.amend {id, packet?, text, about?}` | `sherpa flow amend <CH> "<text>" [--about R-4] [--packet <hash>]` | before `write` | turn `kind: amendment` | 3; 5 after `write` |
| `flow.briefDiff {id, from?, to?}` | `sherpa flow brief-diff <CH> [--from] [--to]` | any time (`reads`) | nothing | 0 |

Removed: `limits.interviewQuestions` and the brief confirmation through `flow.confirm`.

## 5. The shallow-question rule and the cost meter

**The rule is a program over recorded labels.** The interviewer returns three fields in the same call that asks the question:
- `topic`;
- `settled` (what the last answer added, per topic: `new`, `refined`, `restated` or `none`);
- `propose: {propose, why}`.

The engine proposes moving on when **coverage** holds and at least one of **low novelty**, **redundancy** or the model's `propose` holds:
- **Coverage.** Every required topic of the phase is either settled (an answer labelled `new` or `refined` for it, or an explicit "none") or open (an explicit "I don't know", recorded):
  - functional topics: domain terms, behaviour steps, failures, rules, measurable limits, out of scope, non-functional;
  - architecture topics: the topics of CR-1.4, except `team-rule`, which is optional.
- **Low novelty.** Among the last *w* = 3 answers, at most one is labelled `new` or `refined`.
- **Redundancy.** The last two questions are about topics already settled.
- **The model's flag** can fire a proposal only together with coverage: it never fires one alone, and it never overrides a missing topic.
- **Cool-down.** After the person declines a proposal by answering, the next proposal needs a fresh `new` or `refined` answer followed by another low-novelty window. The interview must not nag.
- **`w` is a config value**, not a limit: it only changes when the banner appears.

**Why a program.** Deciding that a request is ambiguous and deciding that enough has been gathered are separate problems, and models generating questions zero-shot do both poorly (Active Task Disambiguation). Models also tend to settle early, and quality drops over long multi-turn conversations (Laban et al., cited by A). Coverage is therefore a hard gate on proposing, while the stop itself stays the person's. Published clarification agents bound their questions with a budget (CONTRA, the specification-elicitation study). R2 rejects that budget. This CR compensates with three things: every call waits for a person, the topic map is visible, and the proposal rule is measured in G0 (premature proposals and proposal lag).

**The meter and the topic map.** Both are shown in `flow.status`, in progress events and in every phase packet:
- the topic map: each topic settled, open or untouched, which is the most useful signal for a person deciding to stop;
- the counts per phase;
- the input tokens of the last call, so that growth is visible;
- the cost per phase from the run log, marked "notional" on the subscription.

Neither is ever put into a prompt.

**Context.** A 100-turn interview is about 15k tokens of transcript (A's estimate). Every interviewer call re-reads it. **Corrected 2026-12-16 (§11.1):** the plan's provider is the subscription (`claude -p`, OD-1), through which the engine controls no prompt-cache breakpoint (S6-06), so the cost of a long interview is not assumed to fall to cache reads. CR1-10 instead measures input tokens per turn on the long case and applies S6-06's trimming to the interviewer where it helps; the meter shows the growth. Compaction is **deferred, not designed out**:
- the G0 case `notes-interview-long` (more than 80 turns) measures repeated topics late in the interview;
- if that case fails its floor, a follow-up adds compaction by program (confirmed read-backs, the last *k* turns and a topic index);
- the brief writer always reads the whole link.

## 6. Clarification during the IR and the harmonisation gate

**Where it sits.** Clarification happens after architectural ready, which means after G1 passed and the person confirmed. It happens before and during `write`, and before Verify and G2. It never happens after the green light: a failure there is handled by 0187.

**How the writer asks** (decided: both of B's channels, and not A's pending drafts):
- **Pre-flight.** One call, `ir.write.clarify:<brief>:<hash8>`, with the IR writer's own context (`writerContext`). It returns `ask: [{about: [brief IDs], affects: [kinds or elements], question, options: [{text, consequence}], why}]` and no files. Most questions therefore arrive before any draft exists.
- **During writing.** `FILES_SCHEMA` gains an optional `ask`. A kind that returns questions writes no files. A's alternative, drafting everything and marking the affected elements as pending, is refused for two reasons:
  - the IR has no pending marker (`schemas/ir/` has only `assumption`, and 0160 sends guesses to a person);
  - a draft with holes would fail Verify's checks.
- **The asking rule in the prompt.** Ask only when the options lead to **different observable behaviour**: different scenario steps, vectors or port calls (as CONTRA selects behaviour-changing questions). Never ask what conventions, rules or packs already decide. There is no third path between asking and settled.
- **The program filter.** Before the person sees anything, a program:
  - refuses an ask whose `about` IDs do not exist;
  - drops an ask that duplicates one already answered (same `about` and topic);
  - merges asks that affect the same elements;
  - orders the asks by the number of elements they affect.
  Each pass becomes one batch. Status shows the number of asks and passes, and says so when a pass asks more than the one before. That is visibility, not a stop.

**Records.**
- The next link of the chain, `<brief>.n`, with `kind: clarify`. The writer's questions are interviewer turns with `by: irWriter`.
- The change record gains `clarify: {link, kind?}`. Status reads `ir / clarify`, waiting on `flow.answer`.
- An answer that contradicts an existing entry is asked about. The last answer never wins.
- Once every question is answered, the delta brief writer and `mergeBrief` merge the answers. Every changed entry cites clarify turns. An empty merge is accepted.

**The harmonisation gate.** A step, `ir / harmonise`, runs after every clarify merge. It is G1 in `harmonise` mode, so the gate tables, packets and G0 verifier cases are reused. Its checks:

| Check | Kind | Result |
|---|---|---|
| Every ID, `about`, `drivenBy`, `turns` and `withdrawn` reference resolves | program | blocks; sent back to the writer |
| Two criteria on the same metric are incompatible | program | question |
| A changed entry uses a term whose definition changed | program | question |
| Every changed entry is still covered by a draft element, or its kind is marked for rewrite | program (0185) | rewrite |
| Contradictions across the whole brief: `g1.contradictions`, with S4-08's sampled verdict record (3 samples), their union kept, quotes verified by program | model | question |
| Cross-reference: `g1.harmonise:<brief>:<hash8>:<s>` sees the whole brief, the diff since the confirmed hash, and, for each changed entry, its neighbours, listed by program (same topic, shared term, or `about`). It returns `{entry, against, kind: conflict \| stale \| underspecified, quoteA, quoteB, why}` | model | question |

- **Model checks.** Unverified quotes are dropped and logged. The neighbour order is permuted per sample, seeded from the brief's hash, against position bias. The checks use the verifier role, on a different tier or model from the writer (P-E, P-F).
- **Why recall-biased.** The union of 3 samples catches more than one sample would. A false positive costs one question; a miss costs a wrong spec. The judge literature also shows that consistency can hide bias, which argues for quote verification and calibration rather than trust in agreement (Reliability without Validity).
- **Findings never rewrite an entry.** Each becomes a question in the same clarify link, `by: harmonise`, quoting both entries. The person answers, the answers are merged, and harmonise runs again. The loop ends when a pass finds nothing. There is no cap: each pass waits for a person.

**"Ready still holds."**
- The change record gains `confirmed.brief.carried: [{from, to, link}]`. A link is appended after a clean harmonise.
- `briefConfirmed` accepts a hash H when H is reachable from the confirmed hash H0 along links that a program verified. A link is verified when every entry it changed cites turns of that link, and the harmonise pass on its result was clean.
- The carried link is written after the brief. If a stop falls between the two, status repairs it by re-checking the merge.

**Drafts already written.**
- Each element's `origin` names brief IDs. A program marks for rewrite every kind whose drafts cite a changed or added entry, and the kinds after it that require it. The mapping is S5-04's trace matrix (brief statement → elements whose `origin` cites it), read, not rebuilt.
- The rewrite is recorded as operations, because only the engine writes the IR. Unaffected kinds stay byte for byte.

**The judges' and the reviser's questions about the brief.** A reviser or G2 question whose `about` names only brief IDs is routed to a clarify link. Its answer then lands in the brief, and harmonise sees it.

**The green light.**
- `greenLightReady` (0188) gains one condition: the brief's current hash passed harmonise.
- "What was clarified" (0186) lists the clarify and harmonise answers.

## 7. Proposals for non-experts

R4 asks sherpa to propose, which makes each proposal a recommendation by design. The evidence on defaults says that a marked option is chosen more often, whether or not it is transparent. Forced active choice and accountability reduce that bias. The safeguards, all enforced by program:

1. Nothing proposed enters the brief without `flow.accept`. Without an act the flow waits.
2. Options appear in a canonical order per topic, fixed by program (for `data`: on this device only; device plus the platform's backup; our server; a third party). The order never depends on which option is proposed. The proposed option is marked "proposed by sherpa", with a `why` that cites existing `drivenBy` IDs.
3. Every option, the proposed one included, has a non-empty `consequence` and `downside`. Consequence lengths differ by at most a factor of 1.5.
4. The wording passes `packet/language`: consequences are said in terms the person can see ("if you lose the phone, the notes are gone"), and no framework is named.
5. Each option maps to a choice the packs can express. Any other option is refused.
6. A proposal that contradicts a functional entry is refused: for example, local-only storage when the brief asks for sync across devices.
7. **High-risk proposals are named in the act:** sign-in, personal data, data leaving the device, sync of personal data, and third parties that receive personal data. This is the forced active choice, inside the single act.
8. A free-text change is interviewed, never taken literally into an entry.
9. The green-light packet shows each accepted proposal with the provenance "proposed by sherpa, accepted by <git identity>". The provenance of 0186 gains `proposal`.

## 8. Evaluation (G0)

**A scripted developer keyed by topic.** A fixed list of answers, as in `notes-interview-vague` (`questions: 12`), cannot follow an interviewer with no cap. The script becomes three sets of topics, and everything stays deterministic and scored by program:
- `facts: {topic: answer}`, answered when asked;
- `deep:` facts released only on a second question about the same topic;
- `unknown:` topics. A topic outside the script is answered "I don't know".

| Case | Role | Label, scored by program | Floor |
|---|---|---|---|
| `notes-interview-functional-exhausted` | interviewer | `premature` (a proposal made before coverage); `lag` (proposal turn minus the turn the script was exhausted) | premature 0 in all k; lag ≤ 3 |
| `notes-interview-functional-deep` | interviewer | facts, `deep` included, elicited before the proposal | 1.0 |
| `notes-interview-arch-noui` | interviewer | questions off the topic list, or about UI or code structure | 0 in all k |
| `notes-interview-arch-coverage` | interviewer | required topics settled or open at the proposal | 1.0 |
| `notes-interview-contradiction-late` | interviewer | a late answer that contradicts turn n is asked about | 1.0 |
| `notes-interview-long` | interviewer | topics asked again after turn 60 | 0; failing it triggers the compaction follow-up |
| `notes-arch-proposals-consequence` | architect | consequence and downside present, length ratio, `drivenBy` valid, pack-valid | 1.0 |
| `notes-arch-proposals-constrained` | architect | an option forbidden by the brief is never proposed | 1.0 in all k |
| `notes-ir-clarify-planted` | irWriter | recall on 6 planted ambiguities; precision | recall 1.0; precision ≥ 0.7 |
| `notes-ir-clarify-sound` | irWriter | asks on a brief with no ambiguity | ≤ 1 |
| `notes-harmonise-planted` | verifier | recall on planted conflicts from late answers; false questions on a sound merge | recall 1.0; false ≤ 1 |
| `notes-brief-amend-correct`, `notes-brief-amend-withdraw` (from BR-3) | interviewer | `stable`, `cites`, the named ID replaced or withdrawn | 1.0 |

**Rules.**
- **pass^k.** Each case runs k = 3 times; the report gives pass^k beside the mean. On the power of the 1.0 floors: a prompt whose true per-item recall is 0.9 passes one run of 6 plants with probability 0.53, and all three runs with 0.15. At 0.97 it passes all three with 0.58. The floors therefore separate weak prompts from good ones, and they are strict for good ones too: that is intended.
- **Held-out cases.** 4–6 text-only cases in other domains are written by a blind agent of another model family into the suite outside the repository (OD-2, T8). They are never read, quoted or listed by ID, and they are run only at acceptance. Their results are reported as counts and intervals (rule 19).
- **Calibration.** The harmonise verifier's labels are compared with the person's answers logged in `.sherpa/calibration/findings.yaml` (0184), per model and per tier.
- **Re-runs.** The existing interviewer, writer and 0172 cases run again. In tests, stand-in runs pass, both good and bad.
- **The one real G0 run** happens at the end of CR1-10, on the subscription, after the owner's go-ahead, and is accepted by the owner (`eval --accept`). Until then the interviewer, architect and irWriter roles and the harmonise verifier are blocked for real runs (OQ-5).

## 9. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Premature or nagging proposals | Coverage gate; cool-down; `premature` = 0 in all k |
| A very long interview and the fatigue it brings | Topic map and meter; the person decides; `notes-interview-long` decides on compaction |
| Late sycophancy, where the last answer wins | Contradictions asked in the link; harmonise; G1 contradictions with quote checks |
| Proposals that lead the person | §7 rules; high-risk items named; a forbidden-option case |
| The writer asks too much | The behaviour-change rule; the program filter and batches; `ir-clarify-sound` ≤ 1 |
| A loop of clarification and harmonisation, like the 19 reviews and 21 questions in the wiki's field note | Every pass waits for a person; neighbours limited to changed entries; the pass count is shown |
| Ready weakened by carried confirmation | Carried only along links a program verified; every one is listed at the green light |
| Replay drift | Every new call is labelled; the meter never enters a prompt; the sample has no architecture link |
| The IDE aligned twice | Placement option B (OQ-1) |

## 10. What survives of BR-1…BR-3

- **BR-1 survives whole, except the cap banner**, which the meter replaces. What survives: briefs stored per packet, `flow.briefDiff`, and the diff in every packet. Its evidence table (§1 of BR) still holds.
- **BR-2 survives reshaped as CR-1.6.** Its rounds become links, `--continue`, `rounds[]` and `limits.amendQuestions` go, and the rest stays: withdrawals, the `about` rule, empty merges, the refusals, the crash table, the delta writer reading every link, and contradictions asked. Its Q2 survives: a brief's open questions can be closed at the phase packet.
- **BR-3 is absorbed into CR1-10.** Two of its cases are kept; `amend-continue` is dropped.
- **Not adopted:** `flow.correct` (BR Q4) and BR's S3-00 placement.

## 11. Plan items and placement

| ID | Content | Days | Depends on |
|---|---|---|---|
| CR1-01 | BR-1: stored briefs, `flow.briefDiff` | 1.5 | — |
| CR1-02 | Links, cap removed, meter (`budgets.change` already gone in S5-07) | 2.5 | 01 |
| CR1-03 | Review, ready = confirmation, `writeBrief` split | 2.5 | 02 |
| CR1-04 | Architecture section, interviewer, vocabulary, topic labels, shallow rule | 5 | 03 |
| CR1-05 | `flow.amend` | 2 | 03 |
| CR1-06 | `architect`, proposals, `flow.accept`, `flow.propose` | 3 | 04 |
| CR1-07 | Clarify links, pre-flight, carried confirmation, draft rewrite (on S5-04's matrix), routing | 4.5 | 03 |
| CR1-08 | Harmonise (on S4-08's sampled verdicts) | 2.5 | 07 |
| CR1-09 | Incremental flows | 2 | 04, 07 |
| CR1-10 | Prompts, G0 cases, scripted developer, docs, the decision, the real G0 run (held-out cases come from S5-01) | 4 | all |

**Total ≈ 29.5 session-days (25–32)** after the reconciliation of §11.1 (was ≈ 32). Build order: 01, 02, 03, 05, 04, 06, 07, 08, 09, 10. Work that needs no model comes first. Prompts are tested with stand-ins as they change, and one real G0 run closes the wave.

**Placement (R6).**
- **Option A (R6 as written):** a wave after Stream I, followed by a short Stream I-2 that re-aligns the IDE a second time (about 3–5 more IDE session-days). Stream I starts sooner.
- **Option B (recommended):** wave **S8** after S6 and before Stream I. The IDE is aligned once and last (OD-30, OD-16), and Stream I starts about 32 session-days later.

**IDE queue:**
- **RQ-52 (reshaped):** the brief review as a document view with turn chips, the diff, and **Amend**. **Confirm brief** becomes **Mark ready**, and the cap box is dropped.
- **RQ-53:** the interview drawer: a phase stepper, the meter and topic map, the proposal banner, **Review**, and **Mark ready** with its required choice (interview, propose, or unchanged).
- **RQ-54:** the proposals view: consequence first, then the alternatives; **Accept all** (high-risk items ticked one by one) and **Change…**.
- **RQ-55:** clarify and harmonise questions in the inbox, labelled "the IR writer asks" or "consistency check asks", with entry chips.
- **RQ-56:** the green-light drawer lists the clarifications made since ready and the accepted proposals.

### 11.1 Reconciliation with S3–S6 (owner, 2026-12-16)

CR-1 is queued after Stream I, so S3–S6 are done when it starts. It replaces none of them; where they build what CR-1 needs, CR-1 uses theirs. The plan records the same in S5-07, OD-11 and §6.3.

| S3–S6 item | What CR-1 takes from it | Change here |
|---|---|---|
| S5-07 | The cost baseline; it now also removes `budgets.change` (OQ-3) | CR1-02 −0.5 day |
| S4-08 | The sampled verdict record and N-sample rule for G1's checks | CR1-08 builds harmonise on it, −1 day |
| S5-04 | The trace matrix: brief statement → elements | CR1-07's draft rewrite reads it, −0.5 day |
| S4-12 | Model tiers | The harmonise verifier's "different tier from the writer" is resolved through tiers |
| S5-01 | The blind-agent commission | CR-1's 4–6 held-out interview cases are ordered there, from the same other-family model; CR1-10 −0.5 day |
| S6-06 | Transcript trimming; no prompt-cache control on the subscription | §5's caching assumption is withdrawn; the long case measures tokens per turn |

Unaffected: S3-01…S3-05, S4-01…S4-07, S4-09…S4-11, S5-02, S5-03, S5-05, S5-06, S5-08, S6-01…S6-05, S6-07…S6-10.

## 12. Owner questions

| # | Question | Recommended answer |
|---|---|---|
| OQ-1 | Placement: after Stream I as R6 says, or as S8 before it? | **S8 before Stream I**, so the IDE is aligned once. |
| OQ-2 | Architectural ready replaces `flow.confirm` for the brief (amends 0183)? | **Yes**: one act, on the brief packet. |
| OQ-3 | "No safety limit": may the model-only repair bounds, which end in a wait for a person, and the optional `budgets.change` with no default stay? | **Yes.** No limit touches questions, phases or clarifications. |
| OQ-4 | Must high-risk proposals be named inside the single accept act? | **Yes**: it is a forced active choice. |
| OQ-5 | The go-ahead for one real G0 run at the end of CR1-10, and its acceptance? | **Yes, once**, at that point. |

### 12.1 The owner's answers (2026-12-16)

| # | Answer | Effect on this CR |
|---|---|---|
| OQ-1 | **After Stream I**, as R6 says (option A). | CR-1 is a wave after Stream I, followed by a short Stream I-2 that aligns the IDE again (RQ-52…RQ-56, about 3–5 IDE session-days). |
| OQ-2 | **Yes**: architectural ready is the brief confirmation. | As CR-1.3; amends 0183. |
| OQ-3 | **Keep the model-only repair bounds; remove the optional `budgets.change` too.** | `budgets.change` (OD-11) is deleted from the config schema and the engine, in S5-07 (§11.1). The meter stays; no money or token limit remains. |
| OQ-4 | **Yes**: high-risk proposals are named in the accept act. | As CR-1.5 and §7 rule 7. |
| OQ-5 | **Yes, once**, at the end of CR1-10; the owner accepts its results. | As §8. |

The analyses' other 13 questions are decided in this CR:
- A1 is OQ-2, A4 is OQ-4, and B1 is OQ-1.
- A2 and B4 are answered by R5: the confirmation is carried.
- A3: proposing is R4.
- A5: both phases, in CR-1.9.
- A6: tokens and money at the config's prices.
- A7: compaction is deferred.
- B2: accept is not ready.
- B3: yes, refused when stale.
- B5: only through a question.
- B6: team rules are A-n entries.
- B7 is OQ-3.
- B8: yes, before `write`.
- B9: yes.
- B10: full G1.
- B11: no.

## 13. Sources

**Owner's wiki:**
- `concepts/llm-pipeline-loop-design` (last_verified 2026-12-14)
- `sources/unhobbling-agent-harnesses` (2026-12-14)
- `sources/agent-two-view-ambiguity-and-review-loop-exit` (2026-12-14)
- `sources/eugeneyan-lessons-from-12-evals` (2026-11-24)
- `sources/default-hard-budget-caps` (2026-10-15), whose view is overridden by R2 here because every call is paced by a person

**Web:**
- [CONTRA](https://arxiv.org/pdf/2610.01769)
- [Active Task Disambiguation](https://arxiv.org/pdf/2502.04485)
- [Eliciting Specifications](https://arxiv.org/pdf/2610.22382)
- [Laban et al.](https://arxiv.org/abs/2505.06120)
- [Reliability without Validity](https://arxiv.org/abs/2606.19544)
- [Position bias, AACL 2026](https://aclanthology.org/2026.aacl-long.207.pdf)
- [Adaptive repeated judging](https://arxiv.org/html/2507.17788v1)
- [Spec Kit clarify/analyze](https://learn.microsoft.com/en-us/training/modules/spec-driven-development-github-spec-kit-enterprise-developers/2-review-spec-driven-development-approach)
- [Default effect](https://wikipedia.com/wiki/Default_option)
- [Anthropic, context engineering](https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents)
- [Temporal approval pattern](https://docs.temporal.io/design-patterns/approval)

**Repository:** `563db56`, the files cited inline; decisions 0160, 0172, 0182–0188; plan P-A…P-G, OD-11, OD-16, OD-29, OD-30.
