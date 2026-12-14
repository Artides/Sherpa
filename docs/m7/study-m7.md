# M7: study before code

2026-12-12 · brief: `docs/review/6-spec-brief.md` (R4, R5, E0, "M7"), plan `docs/review/3-piano-rivisto.md` §M7 · follows M6b (`docs/m6/report-m6b.md`). Signatures: real keys are a final follow-up (`docs/followups.md`); every run here signs with `sherpa approvers simulate` on a copy.

[V] what I verified in the code; [P] what I propose.

## 1. Where each part of M7 touches the code

### 1.1 The scenario writer (R4)

- [V] The role exists only in the config schema (M6a, 0049). Today the IR writer writes the scenarios together with the rest of a feature (`prompts/ir-writer.md`), so the scenarios and the transitions come from the same reading.
- [P] `prompts/scenario-writer.md` and `sherpa scenario propose <ir> [--run <id>]` (RPC `scenario.propose`). The engine builds its context from an allowlist, by program: the intent (the approved brief, the brief's decisions in force on the spec side, the conventions), the **vocabulary** of the IR (IDs, titles and types of states, events, view nodes, ports and their outcomes, catalog keys and texts), the existing scenarios, the semantics page and the scenario schema. Never transitions, guards, use-case steps, `visibleWhen`/`enabledWhen`, derived expressions, a path under `generated/`, `native/` or `.sherpa/units/`, or a diff reader's output. A check on the assembled text refuses the call before it is made (`scenario/context`): CEL operators, a guard key, a forbidden path. A negative test for each.
- [P] Its answer is a list of scenarios in the schema's form; a program adds them to the draft as operations recorded in the operation log (`role: scenarioWriter`), as the reviser's are. The IR writer stops writing scenarios: the feature is written without them, then `scenario propose` fills them (question 1).
- [P] **Locked scenarios.** When a person approves a behavior packet, the scenarios it showed are locked: the freeze writes `lock: sha256:…` on each, a program operation. G2 layer 1 fails with `scenario/locked` when a patch (the reviser's, or any other) changes a locked scenario or removes it. Today nothing is locked before the first freeze, so in E0 the locks are born at the four freezes and matter from the next version.
- [P] **The G0 case `notes-scenario-blind`** (kind `scenario`): the scenario writer gets the context of the sample's feature 0.2.0 as the allowlist builds it, with the intent of the change from 0.1.0 to 0.2.0; a program judges its scenarios with the interpreter: they must fail (or not run) on feature 0.1.0 and pass on 0.2.0. Recall = share of the intended changes a passing, discriminating scenario covers. Measured on Opus and on Sonnet (real calls, section 4).

### 1.2 `ir write` one file at a time

- [V] `writeIr` writes every file of a brief in one call and, on refusal, asks again for all of them with the diagnostics (`src/core/spec/writer.ts`, up to `writerAttempts`).
- [P] One call per file in freeze order (domain, ports, feature, composition), each with the files already written as frozen context. The first attempt writes the file; from the second, the reviser answers the deterministic diagnostics with operations (0048), so the file is never rewritten whole after it exists. The operation log records each step. `sherpa ir write <brief> [--only <ir>]`.

### 1.3 The policy's verdict, in shadow (R5)

- [V] Only people approve; freeze writes the record of the approval it found (0016). `POLICY = /^policy@/` is already refused at `gate approve` (M6a).
- [P] `src/core/policy.ts`: `verdict(ws, file)` computes P1–P8, each with its evidence, from programs only:
  - P1: G2 layer 1 clean, and the draft is the end of a replayable chain (0047).
  - P2: every scenario of the version was added by `scenarioWriter` (operation log), was shown in a signed behavior packet, and is locked.
  - P3: the mutation score over `limits.mutationScore` (default 0.8, question 4), and every mutant of a changed element killed.
  - P4: coverage both ways with nothing uncovered or untraced; no assumption new since the last frozen version; no downgraded fact.
  - P5: no open blocking finding of the verifier or the probe.
  - P6: not major, not high risk, not L4, no new variance, no lowered risk (the exception reasons of 0051).
  - P7: each judge role involved has a G0 case over its threshold and the role's G0 fingerprint equals the accepted baseline's; a role with no case is `unmeasured`: it neither attests nor blocks, and the verdict says so.
  - P8: attempts and budgets not exhausted in the run.
- [P] At freeze the verdict is written beside the person's approval (`.sherpa/policy/<ir>-<version>.yaml`), **in shadow**: it decides nothing in M7. `sherpa policy show <ir>`. Nine negative tests: one per condition, built so that only that condition fails, and one with P7 `unmeasured` and P3 missing together.
- [P] **P5 asks the probe to read two different views.** [V] Today it reads the YAML twice. [P] The second reading gets the Markdown projection (`ir view`) instead; disagreement between the readings is still the ambiguity signal.

### 1.4 Budgets

- [V] `budgets.run` (the sample: $5), `ir`, `gate`; `budgets.change` (soft and hard caps) exists in the schema, unused before M13.
- [P] E0's cap is the copy's `budgets.run: 25`, set in its config, not in code: the owner asked for it to be configurable (2026-12-12). Each experiment script takes `--budget` and writes it into the copy.

### 1.5 E0 and the measurements

- [P] `scripts/e0.sh`, on a copy of the sample brought back to its approved brief (no IR, no approvals): simulated signer; real writer per file; G2 rounds, the reviser answering every finding; `scenario propose` for the feature; behavior packets; freeze of the four files; `ir replay` must give the same bytes.
- [P] Measured from the run log, per kind of call (`ir.write`, `ir.revise`, `scenario.propose`, verifier, probe): calls, tokens, cost at API prices, duration; rate-limit pauses of the subscription; human minutes. The same `ir.revise` call measured once more with the `anthropic` provider and prompt caching (question 3). The report recomputes table 6.2 and the estimates of M8–M15.
- Stops (the brief): after two full author–reviewer cycles a file still has blocking probe findings; more than half of the findings become `needs-intent`; over $25; over four human hours.

## 2. Conflicts with recorded decisions

| Decision | What it says | What M7 changes |
|---|---|---|
| 0013 scenarios and vectors | Scenarios are written with the IR | The IR writer no longer writes them; the scenario writer does, from the vocabulary; locked scenarios |
| 0048 reviser | Answers G2 findings | Also repairs the writer's refused attempts, from the second |
| 0015/0016 approvals and freeze | Freeze records a person's approval | Also records the policy's verdict, in shadow |
| 0051 behavior packet | Shows the scenarios | Approving it locks them |
| Probe (M5) | Two readings of the YAML | One of the YAML, one of the Markdown projection |

## 3. Questions whose answers change the work

1. **Who writes the scenarios of a new feature.** [Recommended] Only the scenario writer: the IR writer writes the feature without scenarios, `scenario propose` adds them. That is what makes the scenarios an independent reading of the intent. Alternative: the writer keeps writing them and the scenario writer only adds; cheaper, but P2 could never hold for the first version.
2. **Who reads the packets and answers the questions in E0.** E0 measures human minutes and needs a person's decisions: the questions the reviser asks (`needs-intent`) and the four behavior packets. [Recommended] You, live, when E0 reaches them (the brief caps it at four hours; I expect under one); I sign with the simulated key only after you say "approve" for that packet, and the report says so. Alternative: I decide in your place; then E0 measures no human time and its approvals prove nothing.
3. **The measure with the `anthropic` provider.** It needs an Anthropic API key (none is set here) and costs a few cents of real money. [Recommended] You give me a key for that one call, or we skip it and the report says so. Alternative: skip it now, do it in M9.
4. **The mutation threshold of P3.** The brief gives no number. [Recommended] 0.8, as for the walks (the sample's feature is at 0.898). Alternative: report the score with no threshold until M9.

## 4. What it costs and how long

- Model calls with the subscription (`claude-code`), cost counted at API prices, cap $25 for E0. Estimate: the writer four calls on Opus plus repairs, two to four G2 rounds per file (verifier, probe ×2 per target, reviser), one or two `scenario propose`, the G0 case on two models: **$6 to $15**, under the cap. The rate limits of the subscription may add pauses; they are measured.
- No other model call before E0 except the G0 case of the scenario writer (on Opus and Sonnet, about $1).

## 5. Order of work

1. The scenario writer: allowlist and refusal (tests first), prompt, `scenario propose`, operations in the log, locked scenarios and `scenario/locked`.
2. `ir write` per file, with repair through the reviser.
3. The policy's verdict in shadow, P1–P8, the nine negative tests; the probe on two views.
4. The G0 case `notes-scenario-blind`, run on Opus and Sonnet (first real calls).
5. E0 on a copy, with you at the questions and the packets; measures; report with the recomputed estimates.

Each step keeps `npm test` green; decisions from 0055 on. Stop and report at the end of M7 or at one of E0's stops.

**Answers, 2026-12-12.** The owner approved the study with the recommendation on every question: only the scenario writer writes the scenarios of a feature; in E0 the owner reads the packets and answers the questions live, and the simulated key signs only after their "approve"; the measure with the `anthropic` provider is skipped and the report says so; P3's threshold is 0.8. E0's cap is $25, to be made configurable (the copy's `budgets.run`).
