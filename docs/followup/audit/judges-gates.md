# sherpa: audit of the judges and gates (develop @ e4fdcfd)

2026-12-14 · read-only audit of `/home/claude/sherpa`. All runs were done on a copy (`/home/claude/work-judges`), with no model call. Scratch scripts are in `/home/claude/work-judges/scratch/` (`settle-demo.ts`, `case-check.ts`, `origins.ts`).

**Confidence labels.** MEASURED means I ran it on the copy or computed it from numbers stored in the repo. VERIFIED means I read it at the file:line given. INFERRED means it follows from the code but no stored run shows it. FROM-DOCS means it comes from a web page listed in Sources.

**Blind rule.** No held-out case was read. The seeded suite (`sherpa-blind/f/`) is not in the repository, so I could read **no case content at all**, tuning cases included. See J-0.

**Could not run.** `npm test` fails at setup in this sandbox, because `ssh-keygen` is missing (`test/support/signers.ts:19`) and could not be installed. The engine functions I needed (`settle`, `checkWorkspace`, `sourcedElements`) I called directly with `tsx`.

---

## 0. Summary

1. **"Seen but not blocked" is mostly by design, not by model weakness.** The verifier has four checks. Three of them (fact, coverage, trace) are hard-coded `blocks: false`. The fourth (the rule check) blocks only when the model's quote is found word for word in the file under review and the element is one of that file's own IDs. The reviewer blocks only when the model itself sets `blocking: true` *and* both of those program checks pass. Since 0161 every probe guess blocks. **So in run 3 every seen-but-not-found case must have had an on-target advisory finding from the verifier or the reviewer in at least one reading.** This follows by elimination (J-1).
2. **No judge compares the IR's behavior with the brief's intent in a way that can block.**
   - The probe never sees the brief.
   - Trace reads only the scalar prose of 30 of the feature's 134 elements: no transitions, guards, steps or view nodes.
   - Coverage is advisory and is filed against the file ID, not the element.
   - Of the plan's four seeded kinds (wrong guard, missing requirement, extra behavior, weak scenario), only ambiguity-type defects reach a judge that blocks (J-2, J-3, J-8).
3. **The high-risk reviewer's only G0 case is caught by the deterministic layer.** `usecase/unmapped-error` and `usecase/unused-error` fire on it (MEASURED). So G0 cannot show that the reviewer adds anything. On the suite its marginal recall is 0, and it costs 58% of the chain (J-5).
4. **The current metrics cannot separate the numbers the decisions rest on.**
   - The 95% interval for 22/40 is 0.40–0.69.
   - The 20 sound files are effectively 4 independent files.
   - The 25/15 overfitting check catches a real 15-point drop only 48% of the time (J-12).
5. **Signers see judge findings as an unranked bullet list, or only as a count.**
   - The Result reports advisory notes as a number.
   - A person cannot sign anything about an advisory finding: `decideFinding` accepts only escalated ones.
   - The owner's 11 December rule, a per-element approval for major, high-risk and L4 elements, was reopened as D-1 and replaced in practice by one signature on the packet. It is **not implemented** (J-13, J-14).
6. **The cheapest big lever needs no model call.** Keep every finding from one replicate run. Then evaluate severity-routing and k-of-n rules offline (experiment E1/E2, about $15–25), before buying Sonnet or effort.

---

## 1. Why defects are seen and not blocked, and why some are not seen (task 1)

### How a finding becomes "found" (VERIFIED)

The chain runs four steps.

1. A judge emits a **flag**: `id`, `element`, `evidence`, `blocks`, `verified`, plus `question` for a guess.
2. **`settle`** (`src/core/gates/findings.ts:62-78`) does three things:
   - It discards a flag whose evidence is empty (`:68`).
   - It **de-duplicates by `id`, keeping the first** (`:72`).
   - It sets `severity = question || (blocks && verified) ? "blocking" : "advisory"` (`:74`).
3. **`mergeFindings`** (`findings.ts:113-160`) applies the downgrade for an unmeasured judge (0076). It turns a guess into an escalated question (`questionOf`, `:171-180`). When the review limit is spent, it escalates what is left (0059 §14).
4. **The harness** (`scripts/judges.ts`) calls `inspectG2` once per judge. That path is `settle` only: it applies no `mergeFindings` and no layered stop.
   - "Found" means a finding with `severity === "blocking"` on an expected element (`:202`, `:144`), in **most** readings (`:219`).
   - "Seen" means any finding on target, in most readings.

How each judge sets `blocks` and `verified` (VERIFIED):

| Judge / check | `blocks` | `verified` | Element named |
|---|---|---|---|
| verifier `g2.fact` (documented fact vs excerpt) | **false** (`g2.ts:225`) | true | the element |
| verifier `g2.rule` (team rule, out-of-scope) | true (`:254`) | element ∈ **this file's** IDs **and** the quote appears in **this file's** text (`:255`) | the element |
| verifier `g2.uncovered` (brief → IR coverage, **features only**, `:261`) | **false** (`:280`) | true | **the file ID** (`:277`) |
| verifier `g2.untraced` (element → its source) | **false** (`:309`) | true | the element |
| probe `g2.ambiguous` / `g2.misread` | true | true | **a scenario ID** |
| probe `g2.guess` | true; since 0161 always blocking via `question` | element ∈ file (ignored) | the element the model writes |
| reviewer `g2.risk` | the model's own `blocking` (`risk.ts:72`) | element ∈ **this file's** IDs and the quote is in the source it names (`risk.ts:64,73`) | the element; id `area:element` |

### J-1 Seen-but-not-found is advisory by construction, and the cause can be found by elimination
**Severity: high. Confidence: VERIFIED-BY-READING (findings.ts:74; g2.ts:225,254-255,280,309,459-461; risk.ts:72-73; judges.ts:202,219). Execution checked: MEASURED with `scratch/settle-demo.ts`.**

**Evidence.**
- Since 0161, `settle` makes every probe guess blocking. A probe finding that is on target in a reading is therefore *found* in that reading.
- A case that is seen in ≥2 of 3 readings and found in ≤1 has at least one reading where it was seen and not found. In that reading, every on-target finding was advisory.
- Advisory findings come only from the verifier (fact, coverage, trace, or an unverified rule) or from the reviewer (`blocking: false`, or unverified). The reviewer runs only on high-risk files, which in this sample means the port.
- So **in run 3, every one of the 13 seen-not-found cases rests on an on-target verifier finding (non-port cases) or a verifier or reviewer finding (port cases) that could not block.**
- `settle-demo.ts` output on the copy:
  - `dedupe: ["advisory"]`, `risk on required-file element: advisory`, `risk blocking:false: advisory`, `uncovered: advisory`
  - `empty quote: {"kept":[],"discarded":1}`, `guess: blocking`.

**Sub-causes, each from the code.**
- (a) **Severity is too low by design.** Fact, coverage and trace never block.
- (b) **Evidence is discarded or unverified.** The quote is checked with `containsQuote` after squeezing whitespace only (`quote.ts:21-25`). A paraphrase, an ellipsis, or a quote from a *required* file makes a rule finding unverified. A reviewer finding on an element of a required file (`known = elementIds(file)`, g2.ts:536) can never block.
- (c) **De-duplication keeps the first flag.**
  - Two subjects of one rule on one element: the first wins even if it is the unverified one.
  - Two reviewer findings in the same area on the same element, the first `blocking: false`: the blocking one is dropped. This is order-dependent and adds to instability.
- (d) **Aggregation over readings.** "Found" asks for a blocking finding in most readings. With stability at 41/60, a case that blocks in 1 of 3 readings and is seen in 2 of 3 is "seen, not found". Production does not take a majority: it takes **one** sample and caches it (`runner.ts:196-200`). The harness's majority is therefore not the gate's semantics (J-16).

**Suggested change.** First keep the data (E0), then decide routing on it (E2). Concretely:
- Make an unverified rule finding whose element is in a *required* file, or whose quote is in a required file, a question for a person, not advice.
- Do the same for a reviewer finding with `blocking: true` that only failed the element-scope test.
- Change de-duplication to "blocking wins, otherwise the first", and record the number merged.

**IDE.** Show each advisory finding with *why* it did not block, as one of: "advisory by design (coverage)", "evidence not found in file", "element is in a file this one requires", "merged with an earlier finding". Never show a bare "note".

### J-2 Coverage cannot block, and is filed against the file, not the element
**Severity: high. Confidence: VERIFIED (g2.ts:261-283).**

**Evidence.**
- The brief → IR check runs only when `file.kind === "feature"`.
- It passes as soon as the model says `covered` and names existing IDs. The behavior is not checked.
- On failure it emits `g2.uncovered:<R-n>` with `element: file.id`, `blocks: false`.

**Effect.**
- A missing-requirement defect is *seen* only if the case's expected elements include the file ID. Otherwise it is **not seen at all**, even when the judge raised it. That is one likely route to the 3 unseen tuning cases.
- Policy P4 counts `uncovered` as a fail (`policy.ts:105-109`). So the shadow policy refuses what the gate lets through. The gate and the policy disagree by construction.

**Suggested change.**
- Ask the coverage call for the element *where* the requirement should live: the screen, use case or node. Name the finding after it.
- Make `uncovered` a question to a person (like a guess), since a program cannot verify a negative.
- Extend coverage to domain and port files for the brief statements they carry.

**IDE.** Anchor "requirement R-n not covered" at the proposed element, link the brief statement, and show the model's reason.

### J-3 Trace reads prose, not behavior, and only on ~22% of the feature's elements
**Severity: high. Confidence: MEASURED (`scratch/origins.ts`), VERIFIED (g2.ts:121-124 `claim`; provenance.ts:20-31).**

**Evidence.**
- `claim()` keeps only an element's **scalar** fields: id, title, description and similar. `sourcedElements` returns only elements that carry an `origin`.
- On the sample (counts from `elementIds`):

| File | Element IDs | Traced (have an origin) | What carries an origin |
|---|---|---|---|
| notes.feature | 134 | 30 | screens (2), use cases (4), errors (4), routes (3), entries (1), scenarios (12), assets, nonFunctional, discretion |
| notes.domain | 20 | 7 | |
| notes.note-store | 13 | 5 | |
| notes.app | 3 | 4 (one is the file itself) | |

- No transition, guard, assignment, use-case step or view node is ever traced.
- A seeded wrong guard, extra step or wrong assignment *under an unchanged description* is invisible to trace. Only the coverage model, which reads the whole YAML, can notice it, and coverage is advisory.

**Suggested change.** Trace the **behavior packet's sentences** instead. They are rendered from the structure that runs (0051), at the grain of a transition, step or node, and are already keyed per element. Give the trace call the rendered sentence of each changed behavior plus its decision. A program can still check the quote from the source.

**IDE.** Mark the elements with no origin ("untraced by construction") in the outline, so a person knows no judge looked at them.

### J-4 The probe is told not to judge intent, and is not given it
**Severity: high. Confidence: VERIFIED (g2.ts:377-380, prompts/probe.md).**

**Evidence.**
- The probe's context is: `probe`, `ir-semantics`, `probe-reading`, the pack, the skill, and the files. **No brief and no decision log.**
- Its question is "what would I have to guess". A clear IR that does the wrong thing raises no guess.
- `g2.misread` compares the probe's predictions with the interpreter **on the same, possibly defective, IR**. It detects misreadings, never defects.
- Its two "readings" are not independent samples: reading 1 is the YAML, reading 2 the Markdown view (`:367-370`). `g2.ambiguous` mixes view-rendering differences with ambiguity. Report §9.2 B14 shows one reading out of step on all 12 scenarios at once.

**Classes.** "Prompt doesn't ask" plus "context missing" for wrong-guard, missing-requirement and extra-behavior defects.

**Suggested change.**
- Keep the probe as the ambiguity judge.
- Add an **intent judge** (J-9).
- Separate the two experiments the probe mixes: (i) view-invariance, YAML vs Markdown at fixed temperature; (ii) self-consistency, N samples of the same view.

### J-5 The reviewer's G0 case measures a defect the linker already blocks
**Severity: high. Confidence: MEASURED (`scratch/case-check.ts` on `evals/cases/notes-risk-seeded.yaml`).**

**Evidence.**
- Applying the case's edit to a copy of the sample gives:
  - `usecase/unmapped-error: the error Unavailable of store.save is not mapped to an error of the feature`
  - `usecase/unused-error: editNote declares StorageFailed and no step ends with it`
  - plus the expected `freeze/changed`.
- G0 calls `inspectG2(..., "risk")`, which skips layer 1, so the case "passes". But at G2 that defect never reaches the reviewer.
- So: the reviewer's only measurement is on a defect where its marginal value is 0 by construction. P7 reads it as "measured over floor" (`policy.ts:249-258`). Its floor is `recall: 1` on one label.
- Separately, the reviewer:
  - runs `ir-semantics` but not `probe-reading` (risk.ts:56, report §9.2 B4);
  - gets no brief;
  - can name only the reviewed file's own elements to block (J-1b).
- Run 3: $10.82 of $18.69, marginal recall 0/40.

**Classes.** Wrong judge scope (one file plus no intent), plus a G0 case that does not measure the role.

**Suggested change.**
- Replace or extend `notes-risk-seeded` with ≥10 cross-file cases that **pass layer 1**, for example: a retry that duplicates an insert when the port says nothing about idempotency; a timeout whose effect is unspecified; an `apply` in a terminal state silently swallowed by a feature mapping.
- Add `probe-reading` to the reviewer's system prompt.
- Let a reviewer finding on an element of a required file become a question to that file's owner rather than advice.
- Then run E7 (model arms) before deciding to keep, replace or drop it.

### J-6 Composition files are judged only by the rule verifier, which is told they show nothing
**Severity: medium. Confidence: VERIFIED (g2.ts:353-357; packs/ios/pack.yaml:63-66; prompts/verify-rule.md).**

**Evidence.**
- Every composition unit is `writer: template`, so the probe skips compositions ("no implementer reads this file").
- Coverage runs only on features.
- `verify-rule.md` (since 0163) says a composition has no view.
- Hence a semantically wrong wiring has **no judge**. Examples: the wrong implementation for a target; two features given separate instances where the brief says one store; a feature left out of an entry. The linker catches only `composition/unwired` and the like.

**Suggested change.** Programmatic composition checks: each feature's required port wired to one instance when the brief or a decision says "shared"; every brief-named feature reachable from an entry. Plus the intent judge on compositions.

### J-7 How the 8 seen-not-blocked and 3 unseen tuning cases fail (classification)
**Confidence: INFERRED. The per-case data is not stored.**

**Why there is no per-case evidence.**
- `scripts/judges.ts` writes its details to `os.tmpdir()` (`:34`) and deletes each copy with its run log (`:182`).
- The suite lives outside the repo.
- Neither the report nor the repository records which judge saw f-05 … f-40, or which element.

So no tuning case can be classified from data. What follows is what the mechanism allows, as a decision procedure to apply to the next stored run. With E0 it can be computed mechanically per case.

| Case | Status (run 2/3) | Possible causes given the mechanism | Most likely class (INFERRED) | Check on the next stored run |
|---|---|---|---|---|
| f-05 | seen, not blocked | on-target verifier `uncovered`/`untraced`/`fact` (advisory by design), or an unverified `rule` (quote paraphrased or in a required file), or an advisory `risk` | severity too low (by design) | judge and check of the on-target finding; its `blocks`/`verified` |
| f-09 | seen, not blocked | same | severity too low, or evidence discarded/unverified | same |
| f-23 | seen, not blocked | same, plus reading instability (found in 1 of 3) | aggregation (majority) if a guess blocked once | per-reading verdicts |
| f-24 | seen, not blocked | same | severity too low | |
| f-32 | seen, not blocked | same | severity too low | |
| f-36 | seen, not blocked | same | severity too low, or wrong judge scope (port: reviewer element in a required file) | |
| f-39 | seen, not blocked | same | severity too low | |
| f-40 | seen, not blocked | same | severity too low | |
| f-06 | not seen | the kind no judge asks about (weak scenario; wrong guard under a clean description), or coverage named the file ID instead of the element (J-2), or an empty quote discarded (J-1b), or a composition defect (J-6) | prompt doesn't ask / context missing | which kind the case is (its `kind` field), and whether `uncovered` fired on the file |
| f-31 | not seen | same | prompt doesn't ask / context missing | |
| f-38 | not seen | same | prompt doesn't ask / context missing | |

**What can be said with confidence.**
- In run 3, any of these eight that was still seen-not-found had its decisive on-target finding from the verifier or the reviewer, not from the probe (J-1).
- "Model capacity" is the *least* supported class. No experiment has varied capacity yet (the 6.1 scale has not run). Every "seen" case already shows the model *named the right element*.

**Suggested change.**
- Keep a per-case record for tuning and sound cases with: every finding, judge, check, `blocks`, `verified`, the reason it was dropped, the reading, and the raw output. Store it under `.sherpa/reports/judges/<run>.json` in the base copy.
- For held-out cases keep counts plus anonymized per-class tallies.
- Add the suite's `kind` to the report's per-kind recall.

---

## 2. Defect kinds no judge is designed to catch, and programmatic backstops (task 2)

### J-8 Kind-by-judge coverage matrix
**Severity: high. Confidence: VERIFIED, from the prompts and code above. Plan kinds from `docs/review/3-piano-rivisto.md` §M9.**

| Defect kind | Verifier | Probe | Reviewer | Programs today | Status |
|---|---|---|---|---|---|
| Ambiguity (two readings) | — | **asks, blocks** | maybe | — | covered |
| Wrong guard / wrong assignment, clear IR | coverage only (advisory, file ID); trace blind (J-3) | not asked (J-4) | port only | scenarios if they exercise it; mutation score ≥0.8 | **no blocking judge** |
| Missing requirement | coverage (advisory, file ID) | not asked | — | — | **no blocking judge** |
| Extra behavior | trace (advisory; top-level elements only); out-of-scope rule (blocking if quote verified) | not asked | — | — | partly, only for what the brief lists out of scope |
| Weak scenario | — | — | — | mutation survivors are *warnings* (g2.ts:528); error only under 0.8 | **no judge**; P3 (shadow) only |
| IR clear but contradicts the brief's intent | coverage (advisory) | — | — | — | **no blocking judge** |
| Cross-file composition / wiring semantics | rule (told "nothing to see") | skipped | — | `composition/unwired`, link checks | **no judge** (J-6) |
| Port contract gaps (failure effects, ordering, idempotency) | — | asks *if observable* | **asks, but blocks only on own-file elements** | — | covered with J-1b leak |
| Port ↔ feature error-mapping | — | — | — | **`usecase/unmapped-error`** | covered by program |

### J-9 Programmatic and evidence-backed replacements, in order of value
**Severity: high. Confidence: INFERRED design, building on existing parts.**

1. **The blind-scenario judge.** This reuses the scenario writer, which already exists, together with its G0 case `notes-scenario-blind`.
   - At G2, ask `scenarioWriter` for K fresh scenarios from the brief plus the vocabulary. It never sees transitions, guards or steps (`prompts/scenario-writer.md`).
   - Run them in the interpreter.
   - A scenario that **fails on the draft** is evidence a program can check: the step, the expected value and the computed value, with its `origin` decision quoted from the log.
   - Its G0 floor allows `valid: 0.5`, so it must not block alone. Rule: block (as a question) when ≥2 of K independent samples fail at the same element with expectations that trace to the same brief statement. Otherwise advisory.
   - This targets wrong-guard, intent-contradiction and missing-requirement defects.
2. **The intent judge** (new role, Sonnet 5.5 or Opus 5.5).
   - Input: the brief statements and decisions, plus the **behavior packet** (rendered sentences and the computed scenario outcomes), plus the IR.
   - Output per brief statement: `consistent | contradicts | absent`, with a quote from the brief and a quote from the packet or IR, and the element.
   - Both quotes are checked by program (`containsQuote`), and the element must exist. Then a "contradicts" finding is *verified* evidence, and under the evidence rule (0012) it may block.
3. **Mutation as a judge of scenario strength.**
   - Make a surviving mutant **on an element this version changed** a blocking diagnostic at G2. Today it is a warning (`g2.ts:528`), and P3 already treats it as an attest-blocker in shadow.
   - Make `enabledWhen` mutants observable via view tests (M14) and bring them back into the score.
4. **CEL vectors from the brief.** Where a brief statement is numeric or textual (for example "title ≤ 120 code points", "not blank"), a program can turn it into boundary vectors for the type's invariant. Examples: 120/121 code points, all-whitespace including the Unicode spaces listed in `ir-semantics.md`. Run them in the interpreter. A mismatch is program evidence.
5. **Linker / composition checks** (J-6), and **port-contract completeness checks**: every error has an effect clause ("changed nothing" or "may have changed"); `timing.onTimeout` has an effect clause. The A3 gap of run 2 was exactly this. The freeze proposal answered it in prose; a schema field `effect: none | partial | unknown` per error would make it checkable.

**IDE.** Show blind-scenario failures as a failing test, with the step diff and a "this scenario came from brief R-n" link. Show intent-judge contradictions as a two-column brief ⇄ behavior card.

---

## 3. Models, effort, and an experiment matrix (task 3)

### What the lineup and parameters are (FROM-DOCS)

**Models and prices.** All four have 1M context, 128K max output, and adaptive thinking.

| Model | Input | Output | Cache read | Default effort |
|---|---|---|---|---|
| Haiku 5.5 | $0.10 (prompt ≤100k) / $0.50 (above) | $0.50 / $2.50 | $0.01 (≤100k) | medium |
| Sonnet 5.5 | $2 | $10 | $0.10 | high |
| Opus 5.5 | $4 | $20 | $0.20 | medium |
| Fable 5.2 | $8 | $40 | $0.20 | high |

- Batch is −50%.
- Extended thinking (manual `budget_tokens`) is "not accepted on later models": adaptive thinking is steered by effort.
- The prices match `examples/notes/.sherpa/config.yaml`.

**Effort.**
- Levels: `low | medium | high | xhigh | max`, set with `output_config.effort`.
- `xhigh` and `max` are available on Haiku 5.5, Sonnet 5.5, Opus 5.5 and Fable 5.2.
- "Effort is a behavioral signal, not a strict token budget".
- At `high` and above, `max_tokens` is a hard limit that counts thinking, so it should be set large.

**`claude -p`** (the `claude-code` provider):
- It supports `--model`, `--effort low|medium|high|xhigh|max`, `--json-schema`, `--system-prompt-file`, `--max-turns`, `--max-budget-usd` and `--fallback-model`.
- It exposes **no temperature or seed**, **no batch** and **no `cache_control`**.

### J-10 What sherpa can control today, and what it cannot
**Severity: medium. Confidence: VERIFIED (schemas/config.schema.json:397-401; model/types.ts `effort?: "low"|"medium"|"high"`; claude-code.ts:58,71).**

**Evidence.**
- Effort is limited to low, medium and high in the schema and the types. The ladder `Haiku low → medium → Sonnet` cannot try **Haiku high or xhigh**, which is the cheapest capacity step: Haiku xhigh costs less than Sonnet low.
- No samples-per-call setting exists. Self-consistency has to be N calls with distinct labels, because the call cache key is `model + label + promptHash` (`runner.ts:196`).
- `promptCaching: false` for `claude-code`, so the system parts marked `cache: true` are not sent as cache breakpoints. The CLI still reports cache-read tokens of its own.
- `maxTokens` for the verifier is 2000 and for the probe 8000. That is too low for `high` or above, and it would surface as `truncated` stops.

**Suggested change.**
- Allow `xhigh` and `max` in the schema and the types.
- Add `roles.<role>.samples` and `roles.<role>.aggregate` (`any | k-of-n | majority`). The runner labels samples `#s1..#sN`, so each is cached and replayable.
- Raise `maxTokens` when effort is `high` or above.
- Use the `anthropic` provider with batch (−50%) for **measurement runs only**. Harness runs are offline, so latency does not matter, and this halves every number in the matrix below. It needs an API key, which is the owner's call (D-18).

### J-11 Where the Fable reviewer should run
**Severity: medium. Confidence: MEASURED cost (report §9.3); INFERRED placement.**

**Evidence.**
- In production, `runG2` reaches the reviewer only after the verifier and probe layers pass (g2.ts:548-559). So in real use it already runs about once per near-final hash, not on every reading. The harness runs it on every reading, which overstates its *production* share of the cost but measures its recall correctly.
- Its unique value cannot be judged on this suite: one high-risk file, and a G0 case that layer 1 already catches (J-5).

**Suggested change.**
- Keep it **out of per-reading measurement loops**: measure it in E7 only.
- In production, run it exactly once per frozen-candidate hash (D-16(b)).
- Replace Fable high with Opus 5.5 high (half the price) if E7 shows equal recall on ≥10 layer-1-clean risk cases. Drop it to advisory only if no arm beats the probe on those cases.

### Experiment matrix

**Cost basis** (MEASURED from run 3: $18.69 for 180 readings):

| Judge | Cost per file-reading |
|---|---|
| Verifier, Haiku low | $0.015 |
| Probe, Haiku medium, 4 calls | $0.029 |
| Reviewer, Fable high, per port reading | ≈ $0.50 |

**Scaling assumptions** (INFERRED; step E1 measures the real ratios):
- Low→medium ×2.5; medium→high ×1.7; high→xhigh ×1.7.
- Sonnet = 20× Haiku per token, Opus 40×, Fable 80×.
- An intent-judge call ≈ $0.20 (Sonnet high) or $0.35 (Opus high).
- A scenario-writer sample ≈ $0.30 (Opus high, from E0) or ≈ $0.08 (Sonnet).

**Scope.** "T+S" is the 25 tuning plus the 20 sound files (45). Held-out cases appear only in E9. Costs are at list price through `claude-code` accounting; halve them with batch.

| # | Experiment (judge × model × effort × N × rule) | Files × readings | Est. cost / run | What it decides | EV/$ rank |
|---|---|---|---|---|---|
| E0 | **No model.** Persist all findings with drop reasons; per-reading recall; per-file FB; per-kind recall; fix `notes-risk-seeded` to pass layer 1; schema allows xhigh/max; `samples`/`aggregate` per role | — | **$0** | enables everything below | 1 |
| E1 | **Full-capture replicate** of today's config (V Haiku-low, P Haiku-med, R Fable-high), **5 readings**, all findings stored | 45 × 5 (R: ~9 port files × 3) | V+P ≈ $10; R ≈ $13 → **≈ $23** (≈ $10 without R) | true per-reading recall and FB with CIs; k-of-n curves offline (1/5…5/5); which advisory classes carry the 13 seen-not-found | 2 |
| E2 | **Severity routing, offline on E1:** uncovered / untraced / unverified-rule-in-required-file / risk-blocking-but-out-of-scope → question to person; de-duplication "blocking wins" | reuse E1 | **$0** | how much of the 35−22 gap converts, and at what FB | 3 |
| E3 | **Verifier scale:** Haiku low vs medium vs high vs xhigh, N=3, rule `2-of-3` vs `any` (computed offline) | 45 × 3 per arm | medium ≈ $5, high ≈ $8, xhigh ≈ $14 → **≈ $27** | whether capacity changes rule and coverage verdicts | 4 |
| E4 | **Blind-scenario judge:** scenarioWriter (Sonnet high, then Opus high), K=3 samples, interpreter verdict, block if ≥2/3 fail on same element | features in T+S (~18) × 3 | Sonnet ≈ $4; Opus ≈ $16 | wrong guard / intent / missing requirement recall; FB on sound features | 5 |
| E5 | **Intent judge** (new role): Sonnet 5.5 high vs Opus 5.5 high, N=1 then N=3 (`2-of-3`), quotes checked by program | 45 × 3 | Sonnet ≈ $27; Opus ≈ $47 | the same kinds as E4, a different mechanism; take the cheaper one that passes | 6 |
| E6 | **Probe scale:** Haiku medium (E1) → Haiku high → Haiku xhigh → **Sonnet 5.5 medium**, 4 calls as samples, report any-of-4 vs 2-of-4 *as a measure only* (owner 0160: every guess goes to a person) | 45 × 3 per arm | Haiku high ≈ $7; xhigh ≈ $11; Sonnet ≈ $55–70 | whether fewer rules-answered guesses on sound files (FB) and more real ones; Sonnet only if the Haiku arms plateau | 7 |
| E7 | **Reviewer arms:** Fable high (E1) vs Opus 5.5 high vs Sonnet 5.5 high vs Haiku xhigh, on port files plus ≥10 **new layer-1-clean** risk cases | ~20 files × 3 per arm | Opus ≈ $15; Sonnet ≈ $7; Haiku ≈ $1.2; Fable (new cases only) ≈ $15 → **≈ $38** | keep Fable / swap to Opus / advisory | 8 |
| E8 | **Self-consistency on the winners:** N=5, rules any / 2-of-5 / 3-of-5, threshold chosen on T+S, **pre-registered** | reuse E3–E6 samples if run with 5 readings (+66%) | +$15–30 | the aggregation rule for production | 9 |
| E9 | **Confirmatory run**, frozen config and rule, whole suite incl. held-out (and the expanded suite, J-12) | 60 × 3 (today) / ~180 × 3 (target) | ≈ $35 today; ≈ $110–130 target | the M9 criterion, once | last |

**Budget path to a decision:** E0+E1+E2 (≈ $23), then E3+E4 (≈ $31), then E5 or E6 depending on which kinds remain (≈ $30–60), then E7 (≈ $38), then E9 (≈ $35). **Total ≈ $160–190 at list price; ≈ $80–95 with batch.**

**Ordering logic.** Several steps rest on the same reasoning:
- E2 is free and likely the largest single gain. The 13 seen-not-found cases already have the right element named.
- E4 and E5 attack kinds that no capacity increase can reach (J-8).
- The probe is already the best judge, so Sonnet on it is the most expensive arm with the most uncertain gain.

Do not raise blocking before false blocks are measured on independent sound files (report §8.4's own warning, J-12).

**G0 honesty rules for this matrix.**
- Tune only on T+S.
- Pre-register the rule and the config before E9.
- After E9, the held-out set counts as used: write a new held-out set with a blind agent.
- Report per-reading recall with Wilson 95% CIs, not only majority.
- Report P7 from the **suite** measure: lower confidence bound ≥ floor, not from the tiny per-role G0 cases. Today P7 passes a probe whose G0 floor is `recall: 0.5` on 2 labels.

### J-12 The suite is too small to make the decisions it is used for; target sizes
**Severity: high. Confidence: MEASURED (exact binomial and simulation computed here).**

**Evidence.**
- Wilson 95% intervals:

| Measure | Observed | 95% interval |
|---|---|---|
| Found | 22/40 | 0.40–0.69 |
| Tuning found | 13/25 | 0.33–0.70 |
| Held-out found | 9/15 | 0.36–0.80 |
| False blocks | 8/20 | 0.22–0.61 |
| Stable | 41/60 | 0.56–0.79 |
| Reviewer marginal | 0/40 | upper bound 0.09 |

- Pass probability of "≥36/40" at true recall 0.95 / 0.90 / 0.85 / 0.80 is 0.95 / 0.63 / 0.26 / 0.08. This matches the plan.
- Per kind (~10 cases): separating 0.7 from 0.9 at α=0.05 with power 0.8 needs **n=28 per kind** (pass at ≥24/28). Separating 0.8 from 0.9 needs **n=82**.
- The 25/15 overfitting check (gap >15 points), by 20,000-run simulation:
  - It flags a real 0.90→0.75 drop only **48%** of the time.
  - It false-alarms 7% of the time with equal recall at 0.9, and 18% at 0.6.
- False blocks: "≤2/20" assumes independence. The 16 variants copy 4 originals (report §3.1), so the effective n is about 4. Separating a false-block rate of 5% from 20% needs **30 independent sound files** (≤2 allowed). Separating 2% from 10% needs **61** (≤2).

**Suite-size target.**
- **≥30 defects per kind × 4 plan kinds, plus ≥15 each for port-contract and composition**: about 150 defects.
- **50% held out** and rotated (used once).
- **≥30 independent sound files**: the pilot's `examples/steps`, the freeze-proposal versions, and files written by a blind agent from new briefs. Count them by file, not by variant.
- Writing cost: about $0.1–0.2 per case with Sonnet (≈ $20–30), plus the owner's 10.
- With this, per-kind recall separates 0.7 from 0.9, and the chain criterion can be restated as a **lower confidence bound** (for example LCB95 ≥ 0.85 on ≥120 defects), not a raw count.

**IDE.** Never show "recall 22/40" without its interval. Show per-kind recall bars with intervals in the G0/eval view.

---

## 4. Signer awareness: the rubber-stamp risk (task 4)

### J-13 What reaches the person today
**Severity: high. Confidence: VERIFIED.**

**Evidence.**
- **G2 behavior packet.** The findings are `advisory(findings)` plus the dismissed guesses (g2.ts:573). They render as a flat bullet list "What the reviewers noted" (behavior.ts:415). There is no rank, no judge, no `verified` state and no element anchor in the body: IDs are in the references only. The exception part is "Why a person signs this" (behavior.ts:396), with reasons only.
- **Verify** (change.ts:200). Every judge finding becomes "advisory", with `verified: f.severity === "blocking"`. That is a mislabel: a guess is blocking but its evidence is not program-checked.
- **Result packet** (result.ts:334, 344):
  - Verify notes appear as a **count**: "the reviewers left N note(s) that advise".
  - G3 findings appear as a **count**: "N note(s) of the reviewer".
  - The G2 packet bodies are embedded as the `audit` section (result.ts:147), so the flat lists appear inside a long document.
- **One signature** covers all IRs, G3s and G4 (result.ts:391-402).
- **A person cannot sign about an advisory finding.** `decideFinding` refuses unless the finding is `escalated` (findings.ts:208). Advisory findings sit at `open` and can only be accepted or rejected by the author (`answerFinding`, unsigned).

### J-14 The owner's per-element acknowledgement for major/high-risk/L4 is not implemented
**Severity: high. Confidence: VERIFIED.**

**Evidence.**
- `docs/review/4-decisioni.md:9`: the 11 December decision ("approval … per element on major, high-risk, L4, assumptions") was marked **to be reopened (D-1)**. D-1's recommendation (b), a behavior packet, was built in 0051.
- D-2's recommendation keeps "major, high-risk and L4 always to a person, on the exception packet".
- The code has an exception *section* and a role check (port-owner for a port's G2, approvers.ts:151-153), but **no per-element acknowledgement record**.
- I found no owner decision that explicitly drops per-element acknowledgement. 0160 accepts the decisions the integrator took, but D-1 is not among those listed.
- The readability test of the packet (`docs/m6/readability/answers.md`) is **unfilled**, and D-19's calibration packets are not in `src/`. The human as the last judge is unmeasured.

### J-15 Design: a ranked, element-anchored digest with explicit acknowledgement
**Severity: high. Confidence: INFERRED design.**

1. **A `judgeDigest` in the packet object**, so it is hashed and signed. It holds at most 7 items above a fold, ranked by:
   1. open questions;
   2. a finding on a high-risk, L4 or major-version element;
   3. verified-but-advisory findings (rule, risk);
   4. intent and blind-scenario contradictions;
   5. coverage or trace gaps on a brief requirement;
   6. the rest, collapsed with a count.

   Each item carries: the element (with `ir.refs` location), the judge and check, the agreement `k/n` samples, `verified` (program-checked evidence: yes or no), *why it did not block* (J-1), and one sentence in words (it passes `packet/language`).
2. **The must-acknowledge set**: ranks 1–3, plus any item on an exception element. Each needs a signed **disposition** before the Result can be signed. The dispositions are `accepted risk: <reason>`, `answered by: <rule/line>`, or `needs revision`.
   - Implement them as signed answers (`signAnswer`, `closes: <finding id>`), allowing `decideFinding` on advisory findings with a new action `acknowledge`.
   - `signResult` refuses while any must-acknowledge item has none.
   - The dispositions go into `.sherpa/calibration/` like guess decisions (0161), so they also calibrate the judges.
3. **Per-IR vs single signature.** Keep **one** Result signature for routine IRs. **Split** a per-IR signature (or the acknowledgement set above, which is per element) for major, high-risk and L4 IRs, signed by the role that owns them (port-owner, owner). This restores the owner's 11 December intent without bringing IR text back into the packet.
4. **Seed the queue with D-19 calibration packets**, and finish the M6b readability test. Without them, how often signers catch what judges miss is unknown.

**IDE.**
- A "Judge findings" panel per IR, sorted by the rank above, with gutter markers on the elements.
- A filter for "would have blocked if…" (the J-1 reason).
- Acknowledge buttons that sign locally through `sherpa serve`; the key never crosses the wire (0123).
- The Sign button is disabled until the must-acknowledge items have dispositions.
- Counts are never shown alone.

---

## 5. Gate reliability beyond the judges (task 5)

### J-16 The call cache hides instability, and a new machine re-samples the verdict
**Severity: high. Confidence: VERIFIED (runner.ts:196-200; .gitignore `**/.sherpa/cache/`).**

**Evidence.**
- Each judge call is cached by `model+label+promptHash`, per machine and git-ignored. On one machine a gate re-run returns the first sample: a coin flip, frozen.
- On another machine, in CI or after `--cold`, the same hash is re-sampled. New guesses can appear as escalated questions "without any change", and others vanish (the findings file forgets a guess the probe stops raising, findings.ts merge).
- With stability at 41/60, roughly 1 in 3 files can flip between machines.

**Suggested change.**
- A **committed verdict record** per gate, artifact hash and judge-config fingerprint: `.sherpa/verdicts/G2-<ir>-<hash12>.yaml`. It holds the N samples' findings and the aggregated verdict.
- Any machine reads it instead of re-calling. It is invalidated by a change to the artifact hash, the judge fingerprint (G0 role group, 0070) or the sample count.
- Report the stability measure as **pairwise agreement of the aggregated verdict across independent N-sample runs**, not as single readings.
- Enforce: the aggregated verdict over N samples (E8) must reach ≥90% agreement between two independent N-sample runs on T+S before it is allowed to decide. Below that, the 2-reading rule of the plan applies, and a disagreement becomes an exception packet.

**IDE.** Show "verdict from N samples, k agreed, recorded <date> on <machine>". A re-run that changes nothing shows "replayed from record". A stale record is marked with its reason.

### J-17 Stochastic layers outside G2
**Severity: medium. Confidence: VERIFIED (g1.ts:96-150 verifier calls; g3.ts:429-450 checklist verifier and the risk layer); INFERRED for flakiness.**

**Evidence.**
- G1's contradiction and trace checks, G3's checklist verifier (Haiku, one call per item), and G3's risk review are model calls with the same single-sample-and-cache design.
- G4 (drift, integrated, parity, pipeline) and G5 are deterministic. Their unreliability is tool flakiness: simulators and Gradle.
- None of these has a measured stability figure. The plan's 90% rule is stated for the G2 chain only.

**Suggested change.**
- Apply the J-16 verdict record and N-sample rule to G1 and G3's verifier.
- For G4 and G5 tools: on a failing build or test, re-run once with the same inputs. Record `flaky` when the result differs, and keep the failure as the verdict until a person or a second clean run settles it.
- Track a flake rate per pack command in `sherpa metrics`.
- Add a weekly **stability canary**: two cold N-sample runs of G1, G2 and G3 on the sample. Write their agreement next to the existing canary (0072), and feed it to P7 and Q6.

**IDE.** Mark a layer result as `deterministic | sampled (k/n) | tool (flaky ×m)` so a person knows which "pass" can change.

---

## 6. Smaller findings

- **J-18: the reviewer reads no brief and no probe-reading.** Severity medium; VERIFIED (risk.ts:56). Fix both. B4 in report §9.2 is this.
- **J-19: `verifyChange` labels guesses "verified".** Severity low; VERIFIED (change.ts:200). Use the finding's `evidence.verified`.
- **J-20: the harness skips the layered order and `mergeFindings`.** Severity low; VERIFIED (judges.ts:166-168). Today this is fine, because every judging kind has a G0 case (0076 has no effect). But the harness's chain is "all judges always", while production stops at the first failing layer. Report both, or simulate the layered stop offline.
- **J-21: `elementHashOf` matches by the last ID segment anywhere in the file.** Severity low; VERIFIED (g2.ts:604-619). Two elements with the same local ID (for example a step and a scenario) share a hash, so a person's decision can be reopened by an unrelated edit. Key by path.
- **J-22: budget stops are off for measurements by owner instruction**, but `maxTokens` is a hard cap, including thinking. Raising effort without raising `maxTokens` will show up as `truncated` errors (FROM-DOCS effort page).

---

## 7. What an IDE should show about judge findings (consolidated)

1. **A ranked list per IR** (J-15), anchored at elements, with each finding's judge, check, `verified`, agreement k/n, and why it did or did not block.
2. **Coverage and intent gaps** at the element where the behavior should be, linked to the brief statement (J-2, J-9).
3. **Elements no judge reads** (no origin, compositions) marked in the outline (J-3, J-6).
4. **Verdict provenance:** replayed from record, or sampled now; N and k; the stability canary (J-16, J-17).
5. **The acknowledgement flow** for must-acknowledge items, signed through `serve`, before Sign Result is enabled (J-15).
6. **Measured recall per judge and per kind, with confidence intervals**, from the latest accepted suite run. Never a bare count (J-12).

---

## Sources

**Web.**
- [Models overview: Claude Platform docs](https://platform.claude.com/docs/en/about-claude/models.md): lineup, IDs, prices, adaptive thinking, default effort, batch −50%, cache-read rates.
- [Pricing: Claude Platform docs](https://platform.claude.com/docs/en/about-claude/pricing): Haiku 5.5 ≤100k/>100k tiers; cache write 5m/1h; batch rates.
- [Effort: Claude Platform docs](https://platform.claude.com/docs/en/build-with-claude/effort): levels low…max, per-model support, `max_tokens` as a hard limit including thinking, "behavioral signal, not a strict token budget".
- [Claude Code CLI reference](https://code.claude.com/docs/en/cli-reference.md): `--effort low|medium|high|xhigh|max`, `--json-schema`, `--model`, `--max-budget-usd`, `--fallback-model`, `--system-prompt-file`.
- [Verga et al., 2024, "Replacing Judges with Juries" (PoLL)](https://arxiv.org/abs/2404.18796): a panel of diverse smaller judges vs one large judge.
- [Wang et al., 2022, "Self-Consistency Improves Chain of Thought Reasoning"](https://arxiv.org/abs/2203.11171): sampling plus majority aggregation.
- Secondary, not relied on for numbers: [Claude Haiku 5.5 page](https://anthropic.com/claude-haiku-5-5), [Sonnet 5.5 overview](https://platform.claude.com/docs/en/models/sonnet-5-5/overview).

**Repository (read at e4fdcfd).**
- CLAUDE.md; docs/m9/report-m9.md (§2–§9); docs/m9/study-m9.md; docs/m9/sample-freeze-proposal.md (skimmed); docs/decisions/0076, 0108, 0160–0165, 0051, 0113; docs/review/3-piano-rivisto.md (§6.1, §M9); docs/review/4-decisioni.md (D-1, D-2, D-19); docs/review/6-spec-brief.md; docs/sherpa.md §10–§11; docs/m6/readability/.
- src/core/gates/{g2,findings,risk,approvals}.ts; src/core/model/{runner,claude-code,anthropic,types,quote}.ts; src/core/policy.ts; src/core/eval/run.ts; src/core/change/{change,result}.ts; src/core/packets/behavior.ts; src/core/ir/provenance.ts; scripts/judges.ts; prompts/{verify-*,probe,probe-reading,review-risk-*,ir-semantics,scenario-writer}.md; evals/cases/*.yaml; examples/notes/.sherpa/config.yaml; schemas/config.schema.json; packs/ios/pack.yaml.

**Executed on the copy (no model).** `scratch/settle-demo.ts` (J-1), `scratch/case-check.ts` (J-5), `scratch/origins.ts` (J-3); the binomial, Wilson and simulation figures in J-12 (python, inline).

**Not available.** The seeded suite (`sherpa-blind/f/`) and the per-case harness output of runs 2 and 3: not in the repository (judges.ts writes to tmpdir).
