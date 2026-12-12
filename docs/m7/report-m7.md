# M7: stop report

2026-12-12. Branch `m7`. M7 built what it was to build; **E0 stopped on one of its own stops** before any file was frozen. The acceptance criteria of E0 are not met. What follows says what was done, what was measured, why E0 stopped, and what it takes to resume it.

## 1. Built (steps 1–4)

| Step | What | Decision |
|---|---|---|
| 1 | The scenario writer: its context built by program from an allowlist (brief, decisions, conventions, the feature's vocabulary), refused before the call when it would hold a transition, a guard, a code path, a unit people own or a diff reader's output; `scenario propose` as a recorded operation; scenarios locked at freeze, `scenario/locked` | 0055 |
| 2 | `ir write` one kind of file at a time in freeze order, the feature without scenarios; from the second attempt the reviser repairs with recorded operations | 0056 |
| 3 | The policy's verdict P1–P8 at freeze, in shadow (`.sherpa/policy/`, `sherpa policy show`), nine negative tests; the probe's second reading on the Markdown view | 0057 |
| 4 | G0's case `notes-scenario-blind`, measured on Opus and Sonnet; a scenario the schema refuses is refused alone; how a value is written | 0058 |
| 5 | `scripts/e0.sh`; E0 run to its stop; seven engine changes from what it found | 0059 |

The suite: 29 files, 360 tests, green at the last commit (the sample's generated files re-stamped with the new prompts' fingerprint, no model call).

## 2. E0

On a copy of the sample brought back to its approved brief (no IR, no approval after G1), with the simulated signer, `budgets.run: 25`, and this machine's adapter values.

**G0 first.** The engine calls a model for real only after G0 measured it with an accepted baseline, and the sample's baseline was older than the reviser and the scenario writer. The full suite ran on the copy three times: the first two found two faults of the eval cases (a seeded case opened a patch version; a new case counted as a rise in cost), the third passed every case at its maximum and was accepted with the simulated key, on the owner's yes.

**What happened, in order.**

1. `ir write notes`: failed after 3 attempts. The prompt's rule on IDs was wrong, the writer named two files `notes`, and the reviser could not repair a clash between files. Fixed (0059 §1); the second run wrote the four files in 2 attempts, 286 s.
2. `scenario propose notes.feature`: 14 scenarios added, none refused.
3. G2 on `notes.domain`, about eight rounds of probe and reviser. Each round showed a new fault of the engine (0059 §2–7), fixed in turn: a file the reviser broke, layer-1 errors without a way forward, a refusal the reviser was never told, the Markdown escape, a gap of the semantics page, a decision of the owner that did not survive an unrelated patch, the probe asking a domain what its users decide.
4. The owner decided four times: three findings dismissed on the evidence (a screen rule applied to a domain; a question the semantics page answers; a typesetting artefact), one of them applied again on the same quote, and the go-ahead for one last run.
5. Last G2 on the domain, after the probe's fix: one blocking question left, about the domain itself: whether `\S` in `titleNotBlank` follows Unicode `White_Space` (which includes U+0085) or a narrower class. The semantics page does not say. **Stop**, as agreed with the owner.

The port, the feature and the composition were written and the feature has its scenarios; none went through G2. No file is frozen; no policy verdict was written.

**The stop.** "After 2 full author–reviewer cycles on a file the probe still has blocking findings" (the plan). The plan says the problem is then in the probe, the semantics page or the conventions, and must be solved before E1. The run agrees: of the probe's blocking questions on the domain, none was a defect the writer made in the domain; they were gaps of the semantics page (where invariants are checked, `\S`) and a probe that asked a file read alone about its users. Five of the seven changes of 0059 are of that kind.

## 3. Measured

From the run log of the copy (`claude-code` provider, cost at the pinned API prices, which match the price list as read on 2026-12-12).

| Kind of call | Model | Calls | Cost | Model time | Output tokens | Per call |
|---|---|---|---|---|---|---|
| `ir.write` | Opus | 7 | $1.913 | 560 s | 68,603 | $0.27; the feature $0.57, 208 s |
| `ir.revise` (and its second attempt) | Opus | 9 | $1.058 | 345 s | 45,430 | $0.12 |
| `scenario.propose` | Opus | 1 | $0.300 | 99 s | 12,879 | $0.30 |
| `ir.write.repair` | Opus | 4 | $0.153 | 43 s | 4,068 | $0.04 |
| `g2.probe` | Haiku | 36 (12 from the call cache) | $0.100 | 719 s | 198,666 | $0.003; 20 s |
| `g2.rule` | Haiku | 84 (42 cached) | $0.013 | 130 s | 23,616 | — |
| `g2.trace` | Haiku | 126 (107 cached) | $0.008 | 80 s | 72,426 | — |
| **E0** | | **267** | **$3.545** | **32.9 min** | | |

- Wall time of the 35 timed steps: 34 min. No pause for the subscription's rate limits, and no refusal by a budget.
- Human: 4 decisions, each a reply to one message with the evidence; reading time not measured, a few minutes each.
- The measure with the `anthropic` provider and prompt caching was skipped, as the owner decided.

**All real spend of M7**, at API prices, paid through the subscription:

| What | Cost |
|---|---|
| G0 case of the scenario writer, three runs on two models (step 4) | $1.655 |
| G0 suite on E0's copy, two full runs and one case | $1.731 |
| G0 suite accepted on E0's copy | $0.536 |
| E0 | $3.545 |
| **M7** | **$7.47** (plan: $15–25; E0 incomplete) |

## 4. Table 6.2 and the estimates, recomputed from what was measured

| Row of 6.2 | Estimated | Measured | Note |
|---|---|---|---|
| `scenario.propose`, Opus | $0.25–0.50 | $0.30 (E0), $0.30–0.43 (G0) | holds |
| `ir.revise`, Opus | $0.35–0.75 | $0.12 on the domain, $0.11–0.20 on the feature (G0) | 3× lower on these files; a feature in a Change carries more findings |
| G2, verifier and probe, a round | $0.10–0.15 | about $0.015 (4 probe readings, rule and trace checks) | 10× lower: Haiku's price and the call cache |
| Typical one-round Change, not high-risk | $1.27 | about $0.75 with the measured rows | the cost was never the risk |

**The cost is not what the estimates got wrong; the number of rounds is.** 6.2 counts one or two rounds of G2 per Change; the domain took about eight, and each failed round showed an engine fault rather than a defect in the file. Until the probe converges in two rounds on a sound file, an estimate of a Change's time and of the owner's interruptions is not worth recomputing. The dollar estimates of M8–M15 can come down by a third to a half for the rows of G2 and the reviser; the plan's caps (M8 $40–63, M9 $32–58, M10 $25–45) stay as they are, because the rounds may multiply what each costs.

## 5. To resume E0

1. ~~Settle `\S`~~ Done after this report (0059 §8): the question was a real divergence. Both targets read `\s` as Unicode White_Space; the interpreter, the oracle of the generated tests, read it as JavaScript does. Fixed in the interpreter, with a test.
2. Run G0 on the copy again and accept it (the prompts changed: 0059 §4, §5, §7).
3. Resume from the domain on the same copy (it keeps its run log, so the costs add up): G2, then the port, the feature with its scenarios, the composition; behavior packets to the owner; freeze; `ir replay`.
4. The stop stays: if the probe still blocks after two cycles on a file, E0 stops again.

The copy is in the session's scratch space and may not survive a restart; `scripts/e0.sh prepare` makes a new one from the repository.

## 6. Then

The parallel streams of `docs/parallel.md` wait for E0, as agreed: the code streams that do not depend on it (M12, M14, M9's engineering, M10's build) could start now; M8's E1 should not start before E0 freezes four files, because E1 runs the same probe and reviser.
