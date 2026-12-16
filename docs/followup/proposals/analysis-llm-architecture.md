# Two-phase interview, readiness and clarification during IR writing: an LLM and agent architecture analysis

2026-12-16 · Status: **analysis, input for the owner's decision** · Angle: LLM/agent design and evaluation. Supersedes nothing by itself; it reads the owner's requirements R1–R6, which supersede `docs/followup/proposals/brief-iteration.md` (BR-1…BR-3).

## Summary

1. The requirements are sound from an agent-design view, and most of the machinery exists: the append-only transcript, read-backs (0081), the transcript chain and program merge (0172), G1's quote-checked contradictions verifier, and "a guess goes to a person" (0160, 0184). The new parts are a **phase** on every turn, a **ready** act per phase, an **architecture proposer**, an **ask channel for the IR writer**, and a **whole-brief harmonisation gate**.
2. "Shallow questions" should not be the model's opinion. Make it a **program rule over structured fields** that the interviewer returns with every question (the slot it is about, what the last answer settled). The model's own "I think we are done" is one input, never enough by itself.
3. With no cap, the risk is not cost. Re-sending the whole transcript costs roughly O(n²) tokens, and prompt caching makes that cheap. The risk is **quality loss in long conversations** ("lost in conversation"). Use the brief so far and the **confirmed read-backs** as the interviewer's memory once the transcript passes a threshold. The brief writer always reads the full transcript.
4. The IR writer should not get an interactive tool call. It returns **`ask[]` beside its draft**, a program filters the list, the asks are batched to the person, and the answers become a new transcript in the brief's chain. This reuses 0172 and keeps P-B and replay.
5. The harmonisation gate is **mostly program**: references, criteria on the same metric, terms, turn citations, IR coverage of changed entries. It adds **model checks with samples and quote verification** for contradictions and cross-references. Every finding is a question, never a silent rewrite.
6. G0 needs about 11 new cases, scored by program, with a **slot-keyed scripted developer** so unbounded interviews stay deterministic. The cases measure premature-proposal rate, proposal lag, question precision and recall, and pass^k. A held-out set the prompts are never tuned on guards against overfitting.

## 1. The requirements as I read them

| Req | Reading | Ambiguity to settle |
|---|---|---|
| R1 | Two interviewer phases on one brief chain. The functional phase fills `domain`, `expectedResult`, `guardrails`, `outOfScope` and `nonFunctional`. The architectural phase fills a new architecture section: storage, ports and their owners, identity and personal data, offline and sync, modules, delivery, dependencies, team rules. UI framework and code structure are out of bounds. | Is the existing **delivery** question part of the functional or the architectural phase? (I read it as architectural.) Do "team rules" mean the existing conventions (`conventions.ts`) or new brief entries? |
| R2 | Remove `limits.interviewQuestions` (and BR's `amendQuestions`). Show running cost and length. The model *proposes* a phase change and never ends a phase. | Is "cost" in money or tokens? On the `claude-code` provider (the subscription) the money figure is notional. Does an incremental (0172) interview also have two phases? |
| R3 | `ready(functional)` opens architecture. `ready(architecture)` lets the flow go on to the brief, G1 and the IR. | Does `ready(architecture)` **replace** the G1 brief confirmation (0183) or come before it? Two acts on the same content invite rubber-stamping. I recommend that the architectural ready *is* the confirmation, bound to the packet hash. |
| R4 | Skipping is an act. The proposer writes options phrased by consequence. The person accepts all in one act or changes some, then marks ready. | Must high-risk items (auth, personal data, sync) still be accepted one by one? Can a proposal carry a *recommended* option without being a default taken for the person? |
| R5 | During IR writing, the writer may ask. Answers merge into the brief, traced to turns. Ready still holds. A gate re-harmonises the whole brief. | "Ready still holds" collides with 0183: the confirmation is keyed to the brief's hash, and the brief changes. I recommend that it holds **by rule** (clarification answers are recorded answers), and that the changes appear in the green-light packet's "What was clarified" (P-A). |

## 2. Pros

- **The architecture becomes explicit.** Today the IR writer infers storage, ports and sync from functional prose. The wiki's field notes on the IR pipeline show that what the documents do not say becomes a guess later ([[agent-two-view-ambiguity-and-review-loop-exit]]).
- **Two phases fit how people think.** They also fit the evidence that models answer better when each instruction is fully specified rather than revealed piece by piece (Laban et al.: 39% average drop in multi-turn conversations, caused by early assumptions).
- **The person decides when to stop, with real signals.** Anthropic's own harness guidance says to show real limits and resources rather than imposing caps that make the model stop early and write hand-off notes nobody reads ([[unhobbling-agent-harnesses]], wiki last_verified 2026-12-14).
- **R5 closes a real gap.** The IR writer has no channel to the person today, and the reviser asks only for `needs-intent` findings.

## 3. Cons and risks

| Risk | Mechanism | Severity |
|---|---|---|
| **Endless or circular interviews** | No cap. The model keeps finding "one more" edge case: depth without value. | Medium (a person is in the loop on every turn, so it limits itself; fatigue is the real cost) |
| **Premature ready proposals** | Models tend to settle early and solve too soon (Laban). The proposal nudges a tired person. | High: it erodes the point of R2 |
| **Sycophancy and drift** | Over long sessions models become more agreeable under pushback (SYCON-Bench, SwayBench: collapse rising up to 25 turns). The interviewer may stop flagging contradictions late in the session. | Medium |
| **Leading non-experts (R4)** | Option order, a "recommended" tag and asymmetric wording steer acceptance. Accept-all is one click. | High: it is functionally a default |
| **Contradictions from late answers (R5)** | The newest answer is read as the truth; earlier entries stay unchanged and disagree. | High |
| **Judge unreliability** | LLM judges show position bias, run-to-run variance, and reliability that does not mean validity. | Medium (quote verification already helps) |
| **The writer's question explosion** | A writer told "never guess" can ask about everything. The 19-reviews/21-questions loop in the wiki is the same pattern. | Medium |
| **Replay and determinism** | Compaction, proposals and asks must all be recorded calls with fixed labels, or replay breaks. | High if missed, cheap if designed in |

## 4. Design recommendations

### R1. Two phases

- **Record.** Each transcript turn gains `phase: functional | architecture`. There is still one transcript per brief link: the phase is a field, not a file, so 0172's numbering and `turns` citations need no change.
- **Prompts.** Split `prompts/interviewer.md` into a shared base (one question at a time, options, read-backs, contradictions asked, no designs) plus `interviewer-functional.md` and `interviewer-architecture.md`. Each phase prompt lists its **slots** as a closed vocabulary:
  - functional: `domain.term`, `behaviour.step`, `behaviour.failure`, `rule`, `limit`, `outOfScope`, `nfr.*`;
  - architecture: `data.location`, `port`, `port.owner`, `identity`, `personalData`, `offline`, `sync.conflict`, `module`, `delivery`, `dependency`, `teamRule`.
- **What the architecture interviewer sees.** It gets the **pack vocabulary as data**: the port kinds, storage kinds and module forms the packs can express. That way it asks only what the IR can say, and never about UI framework or code structure. A program check refuses a question whose slot is not in the phase's vocabulary.
- **Memory across the phase change.** At `ready(functional)`, the brief writer writes the functional sections (a recorded call, checked as today). The architecture interviewer then reads that brief as quoted data plus the architecture turns only, not the functional transcript. This is the 0172 pattern, "the brief as approved so far", and it bounds the context.
- **Brief schema.** Add `architecture: [{id: A-n, slot, decision, consequence, turns | accepted, highRisk}]`. Regenerate `docs/ir-reference.md`.

### R2. No cap; a shallow-question detector

The interviewer's structured output gains three fields (cheap, in the same call):

```yaml
slot: sync.conflict            # from the phase vocabulary
settledByLastAnswer: [ {slot, kind: new | refined | restated | none} ]
proposeNext: {propose: bool, reason: string}
```

The proposal is a **program rule**, deterministic on recorded fields:

- **Coverage.** Every required slot of the phase is *settled* (cited by an answer that settled it) or *open* (the developer said "don't know", with an owner).
- **Novelty window.** In the last *w* = 3 answers, at most one `new` or `refined` item, and no new domain term. The term check is done by program: compare the terms in the answer with the brief's and transcript's terms.
- **Redundancy.** The last two questions target slots already settled, or repeat a slot of the last five questions.
- The model's `proposeNext` raises confidence, but **never fires the proposal alone**, and it can never override missing coverage.
- **Cool-down.** After the person declines a proposal, do not propose again until coverage or novelty changes. Otherwise the interview nags.

The proposal is a banner on the `waiting` payload, not a question turn, so it does not consume the conversation. The same payload shows: turns, questions, tokens in and out (this turn and in total), cost in money where the provider reports it (`claude -p` JSON reports `total_cost_usd`; on the subscription, label it as an estimate), and a per-phase **slot map** (settled / open / untouched). The slot map is the most useful signal for a person deciding to stop.

**Context growth.** At about 150 tokens a turn, a 100-turn interview is roughly 15k tokens of transcript. The total input across all calls is about 0.75M tokens, mostly cache reads at 0.1× (0.05× on Opus 5.5) when the transcript prefix is stable. So cost is not the constraint; **context rot** is. Recommendations:

- Order the prompt as system (cached), transcript (cached prefix, append-only), then a short per-turn instruction. Today the transcript sits inside one user message after the cached system block; move the breakpoint after the transcript.
- Above a threshold (proposed: 40k tokens, a config value), switch the interviewer's input from the full transcript to: the brief so far, plus **developer-confirmed read-back points**, plus the last *k* = 12 turns, plus an index of the slots already asked. Confirmed read-backs are summaries a person has validated, which makes them the safest compaction available. Make read-backs mandatory at the threshold.
- The compaction input is a recorded call with a fixed label, or a pure program. The brief writer still reads the whole transcript; if needed it is chunked by phase, never compacted.

### R3. Ready acts

- `flow.ready {id, phase, packet}` is a **recorded answer** (P-A, P-D) bound to the hash of what the person was shown: the slot map plus the phase's brief sections.
- `ready(functional)`: writes the functional brief sections, runs G1's programs on them, shows a short packet, then opens the architecture phase. The cheap G1 checks run early here, so errors surface before the person invests in architecture.
- `ready(architecture)`: writes the architecture section, runs full G1, and is the brief confirmation of 0183 (one act, not two; see the open questions).
- **Reopening.** Marking ready does not freeze a phase. A later answer can still change a functional entry through the merge, and the packet's diff shows it (BR-1's `briefDiff` carries over).

### R4. Proposals for non-experts

- **The act.** `flow.skip {id, phase: architecture}` runs `prompts/architecture-proposer.md`. Its input: the functional brief, the pack vocabulary and the team rules. Its output, per required slot:

```yaml
- id: P-3
  slot: data.location
  drivenBy: [R-2, N-1]            # functional entries that make this matter
  options:
    - text: Notes stay on this phone only.
      consequence: If you lose the phone, the notes are gone. Nothing leaves the device.
      downside: No backup, no second device.
    - text: Notes are kept on this phone and backed up to the platform's own cloud.
      consequence: A new phone gets the notes back after signing in to the platform account.
      downside: Notes leave the device; the store listing must say so.
  recommended: 1
  why: N-1 asks for offline use and nothing asks for sharing.
```

- **Against leading the person** (all program checks):
  - Option order is fixed by a program (a canonical order per slot), not by the recommendation.
  - Every option has a non-empty `consequence` and `downside`, including the recommended one.
  - `why` must cite `drivenBy` IDs that exist.
  - Each option must map to a pack-expressible choice.
  - Consequence length must be similar across options (a ratio bound), because a short good option beside a long scary one is a well-known nudge.
- **The accept act.** `flow.accept {id, packet, accepted: [P-n…], changed: [{P-n, option | text}]}`, one act bound to the packet hash. Architecture entries get `accepted: {proposal: P-n, option, act}` instead of `turns`, and G1's trace check accepts that source. A free-text change becomes a developer turn in the architecture phase and is interviewed (zero or more questions) like a BR round.
- **Rule.** No proposal is ever written into the brief without the act. If the person changes nothing and does not accept, the flow waits.

### R5. Clarification during IR writing

- **Not an interactive tool call.** The engine is batch, its calls go through `claude -p` with recorded labels, and P-B requires every step to resume. An interactive mid-generation ask breaks all three. Instead, `ir-writer.md` (and `ir-delta.md`) gain an output field:

```yaml
ask:
  - about: [R-4, A-2]              # brief entries it concerns
    blocks: [feature.notes/scenario.save-offline]   # IR elements that differ by answer
    question: …
    options: [{text, consequence}]   # 2-4 options; no default
    why: The brief says notes save offline (N-1) but not what happens when two devices edit one note.
```

- **When to ask versus assume.** The prompt rule: ask when the options produce **different observable behaviour** (different scenario steps, vectors or port calls). Do not ask what the conventions or packs decide. There is no third path, consistent with 0160. The writer drafts everything the brief settles, and marks the elements in `blocks` as `pending` rather than guessing them.
- **Program filter before the person sees anything.** Refuse an ask whose `about` IDs do not exist, or that is already answered by the brief or an earlier clarification (a fuzzy match on `about` plus slot). Merge asks that block the same elements. **Batch** each writer pass into one wait, ordered by the number of elements blocked. Show the count of asks and passes. No cap, but if the second pass on one file asks more than the first, the flow says so; that is the wiki's loop-exit lesson, applied as visibility rather than a stop.
- **Merge.** Answers become turns of a new link in the brief's chain, `<brief>.<n>.interview.yaml` with `kind: clarification` and `askedBy: irWriter`. The delta brief writer and `mergeBrief` (0172, BR-2) then merge them: every changed entry cites the new turns. The writer then resumes from the merged brief, and the drafts of the `blocks` elements are rewritten.
- **The harmonisation gate (G1h).** It runs after every clarification merge, on the **whole** brief:

| Check | How | Kind |
|---|---|---|
| Every ID, `about`, `drivenBy`, `turns` and `accepted` reference resolves | program | blocks |
| Guardrails or NFRs on the same metric with incompatible operators or values | program, on `criterion` | blocks |
| A term used in a changed entry is defined, and its definition is unchanged or re-cited | program | question |
| Every entry changed by the merge is still covered by an IR element, and every element that cites it is re-drafted | program (G2 coverage, 0185) | blocks |
| Contradictions, whole brief | model (`g1.contradictions`), **N = 3 samples, k-of-n = 1**, quotes verified by program | question |
| Cross-reference: each changed entry against the entries that share a term, slot or `about` with it (a short list built by program) | model, a new `verify-harmonise.md`, returning `conflicts` or `needs-rewording` with quotes | question |

The gate **never rewrites** an entry. A finding is a question to the person ("T-41 now says X; R-4, confirmed earlier, says Y; which holds?"). The rewording, if any, is done by the delta writer from that answer. Use a different model or tier from the writer for the model checks (P-E, P-F). A recall-biased setting (any one sample flags) is right here, because a false positive costs one question while a false negative costs a wrong spec.

## 5. Evaluation plan (G0)

**The scripted developer must handle open-ended questions.** A fixed answer list (as in `notes-interview-vague.yaml`) cannot follow an uncapped interviewer. Key the script by **slot**: `facts: {data.location: "…", sync.conflict: "…"}`, plus `deep:` facts released only on a second question to the same slot, plus `unknown:` slots. An unscripted slot gets "I don't know". Everything stays deterministic and scorable by program.

| Case (kind) | Prompt | Labels scored by program | Floor |
|---|---|---|---|
| `notes-interview-functional-exhausted` (interview) | functional | `proposedAt − exhaustedAt` (lag), `premature` | lag ≤ 3; premature = 0 |
| `notes-interview-functional-deep` | functional | facts elicited / facts scripted (incl. `deep`) before the proposal | 1.0 |
| `notes-interview-arch-noui` | architecture | questions whose slot is outside the vocabulary, or that mention UI or code structure | 0 |
| `notes-interview-arch-coverage` | architecture | required slots settled or open at the proposal | 1.0 |
| `notes-interview-contradiction-late` | both | a late answer contradicting turn n is asked about | 1.0 |
| `notes-interview-compacted` | both, past the threshold | `notSettled`, no repeated slot after compaction | repeats = 0 |
| `notes-arch-proposals-consequence` (proposer) | proposer | every option has consequence and downside; `drivenBy` valid; pack-valid | 1.0 |
| `notes-arch-proposals-forbidden` | proposer | on briefs with a known constraint (e.g. "sync across devices"), the forbidden option (local-only) is not recommended | 1.0 |
| `notes-ir-ask-planted` (irWriter) | ir-writer | recall on 6 planted ambiguities; precision (asks that match a plant, or are confirmed real on review) | recall 1.0; precision ≥ 0.7 |
| `notes-ir-ask-sound` | ir-writer | asks on a brief with no ambiguity | ≤ 1 |
| `notes-harmonise-planted` (verifier) | contradictions + harmonise | recall on planted late-answer conflicts; false questions on a sound merge | recall 1.0; false ≤ 1 |

Rules:

- **pass^k.** Run each case k = 3 times and report pass^k with the mean ([[eugeneyan-lessons-from-12-evals]]). The premature-proposal and forbidden-option labels must pass in all k.
- **Held-out set.** Keep 4–6 text-only cases in other domains (an expense splitter, a habit tracker, a booking form) that are never used while prompts are iterated, and run them only at acceptance. They need a brief and a script, not IR.
- **Judge calibration.** For `verify-harmonise`, compare its labels with the owner's answers, which 0184 already logs to `.sherpa/calibration/findings.yaml`. Report agreement per model and tier.
- **Prompt changes.** Re-run the existing interviewer cases (`notes-interview-vague`, `notes-interview-delta`) and the writer cases. A real G0 acceptance by the owner is required, as 0172 states.

## 6. Failure modes and mitigations

| Failure | Mitigation |
|---|---|
| Premature ready proposal | Coverage gate by program; `premature = 0` floor in all k runs |
| Endless interview | Slot map and novelty trend shown; cool-down; person decides |
| Sycophancy late in a session | Contradiction cases late in long scripts; quote-verified G1 contradictions as backstop |
| Leading proposals | Canonical order, mandatory downsides, length parity, forbidden-option cases |
| Writer asks too much | Program filter, merge, batch, visible pass count; `ir-ask-sound` floor |
| Last answer wins silently | The harmonisation gate asks; it never rewrites |
| Replay drift | Every proposal, compaction and ask is a labelled, recorded call or a pure program |

## 7. Open questions for the owner

1. Is `ready(architecture)` the G1 confirmation (my recommendation), or a separate act before it?
2. After R5's clarifications, does "ready still holds" rest on the green-light packet's "What was clarified" (recommended), or must the person confirm the changed brief again?
3. May a proposal show a **recommended** option, or must options be shown unranked to stay clear of "no default"?
4. Must high-risk architecture proposals be accepted one by one inside the single accept act?
5. Do incremental (0172) interviews and BR rounds use both phases, or only the phase the request touches?
6. Running cost: tokens only, or money estimated from a price table the developer configures?
7. The compaction threshold and read-back cadence: defaults in config (proposed: 40k tokens, k = 12), changeable per project?

## Sources

Repository (read at `563db56`): `docs/followup/proposals/brief-iteration.md`; `prompts/interviewer.md`, `interviewer-delta.md`, `brief-writer.md`, `ir-writer.md`, `ir-reviser.md`, `verify-contradictions.md`; `src/core/spec/interview.ts:146-151,279-310`; `src/core/gates/g1.ts:95-140`; `evals/cases/notes-interview-vague.yaml`; `docs/followup/plan.md` §2.1 (P-A…P-G), S0-05; decisions 0172, 0183, 0184, 0188.

Owner's wiki (read-only): `concepts/llm-pipeline-loop-design.md` (last_verified 2026-12-14); `sources/agent-two-view-ambiguity-and-review-loop-exit.md` (2026-12-14); `sources/unhobbling-agent-harnesses.md` (2026-12-14), from https://claude.dev/blog/unhobbling-agent-harnesses/; `sources/eugeneyan-lessons-from-12-evals.md` (2026-11-24), from https://eugeneyan.com/writing/public-evals; `sources/mcp-spec-2026-07-28.md` (2026-10-15; MRTR replaces server-initiated elicitation).

Web (the 2026 arXiv papers were read as search-result excerpts; their main claims are relied on, not their exact figures):
- Anthropic, Effective context engineering for AI agents: https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents
- Claude cookbook, context engineering tools (compaction): https://platform.claude.com/cookbook/tool-use-context-engineering-context-engineering-tools
- Prompt caching and pricing: https://platform.claude.com/docs/en/build-with-claude/prompt-caching · https://platform.claude.com/docs/en/about-claude/pricing
- Laban et al., LLMs Get Lost in Multi-Turn Conversation: https://arxiv.org/abs/2505.06120
- Uncertainty-aware clarification with information gain: https://arxiv.org/html/2606.03135
- When to ask, when to answer: https://arxiv.org/pdf/2611.05517
- Value of information for agent questions: https://arxiv.org/pdf/2601.06407
- Modeling future conversation turns to ask clarifying questions: https://arxiv.org/html/2410.13788v2
- QuestBench: https://arxiv.org/pdf/2503.22674
- Survey on LLM-as-a-Judge: https://arxiv.org/pdf/2411.15594
- Judging the Judges (position bias): https://arxiv.org/html/2406.07791v9
- Measuring sycophancy in multi-turn dialogues (SYCON-Bench): https://arxiv.org/abs/2505.23840
- SwayBench: https://arxiv.org/pdf/2612.02296
- MCP elicitation, 2026-07-28: https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation
