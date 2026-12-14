# M7: report

2026-12-12. Branch `m7`. M7 built what it was to build, and **E0 froze the four files of the sample from its approved brief**: the domain, the port, the feature with its scenarios, and the composition. Each was signed by its owner on a behavior packet (the simulated signer, on a copy), and each replays from its operation log to identical bytes. To get there, E0 stopped once and showed twenty faults of the engine. They are fixed (decision 0059 §1–§20), each with a test. This report says what was built, how E0 went, what it measured, and what it leaves for the next milestones.

## 1. Built (steps 1–5)

| Step | What | Decision |
|---|---|---|
| 1 | The scenario writer: its context built by program from an allowlist (brief, decisions, conventions, the feature's vocabulary), refused before the call when it would hold a transition, a guard, a code path, a unit people own or a diff reader's output; `scenario propose` as a recorded operation; scenarios locked at freeze, `scenario/locked` | 0055 |
| 2 | `ir write` one kind of file at a time in freeze order, the feature without scenarios; from the second attempt the reviser repairs with recorded operations | 0056 |
| 3 | The policy's verdict P1–P8 at freeze, in shadow (`.sherpa/policy/`, `sherpa policy show`), nine negative tests; the probe's second reading on the Markdown view | 0057 |
| 4 | G0's case `notes-scenario-blind`, measured on Opus and Sonnet; a scenario the schema refuses is refused alone; how a value is written | 0058 |
| 5 | `scripts/e0.sh`; E0 run to the end; twenty engine changes from what it found | 0059 |

The suite: 29 files, 373 tests, green at the last commit. The sample's generated files were re-stamped after each prompt change, with no model call.

## 2. E0

E0 ran on a copy of the sample brought back to its approved brief (no IR, no approval after G1), with the simulated signer, `budgets.run: 25`, and this machine's adapter values.

**Domain (first stop, then frozen).** `ir write` wrote the four files on the second run, after the ID rule was fixed (§1). The scenario writer added 14 scenarios, and none was refused. G2 on the domain took about eight rounds, and each failed round showed a fault of the engine rather than of the file (§2–§7). The last one was a real divergence: `\s` in a CEL pattern is Unicode White_Space on both targets, while the interpreter read it as JavaScript does (§8). E0 stopped there, as the plan says. After the fix it resumed, and the domain froze.

**Port.** This was the hard file. The probe kept asking about overlapping calls, timeouts, cancellation, restarts, the order of the list and thread affinity. The reviser accepted every point and patched, and each patch gave the probe new text. Nothing ever reached the owner, because the engine never had the plan's exit ("3 rounds or 8 questions, then an exception packet"). It has it now (§14): once a version has had `limits.g2Reviews` reviews or `limits.reviserQuestions` questions, whatever still blocks goes to a person, who upholds or dismisses it. Three more faults showed on the way:
- The packet listed answered questions as open and showed operations without their promise in words (§15).
- An owner's uphold never reached the reviser, so it was never applied (§16).
- A reviser's question closed by the n-th answer collided with an earlier one (§12).

Before the exit, the port had 19 G2 runs, 18 revisions and 21 questions. After it, the owner settled the rest in three short rounds.

**Feature.** On the first full G2, all 14 scenarios came out "ambiguous" on both targets, with a dozen guesses about things the file does say. The cause was the Markdown view that the probe's second reading uses: it dropped what a state runs on entry, a route's arrival event, the effects' inputs and outputs, and more. The second reading saw screens that never load or save. The view now shows every value but prose, and a test holds it to that (§17). With that fixed, one real point was left:
- `archiveNote` (unsaved edits; a timed-out save). The owner upheld it and the reviser patched it.

One engine gap was left as well: what an input sends, and what a single-line input does with a pasted line break. The owner decided that the line break becomes a space (§18).

**Composition.** G2 passed every automatic layer on the first run. Its packet said only "The app holds something": it read a field the schema does not have. It now says what the app holds, where it starts, what each port serves and for how long (§19).

**Replay.** `ir replay` checked only the operations since the last freeze, so with everything frozen it had nothing to check. Named, a frozen IR now replays the chain that ended in its freeze (§20). The four files replay to identical bytes: 34, 91, 36 and 4 operations.

**The owner's decisions.**
- **Port, by the owner in person:** 21 reviser questions closed with an answer, 3 upholds and 12 dismissals, each dismissal with its reason and the decisions it cites.
- **Domain:** 4 dismissals.
- **Feature and composition:** decided by Claude on the owner's delegation for the sample app (1 uphold, 3 dismissals, 2 signatures).
- **Engine decisions** stayed with the owner: the exit rule, and the single-line input.

The decision log of the copy ends with 57 entries.

## 3. Policy verdicts (in shadow)

| File | Verdict | Fails | Why |
|---|---|---|---|
| `notes.domain` | refuse | P4 | the tracer: elements "not shown to follow" from decisions that say them in other words |
| `notes.note-store` | refuse | P4, P6 | the tracer as above; P6 because the file is high risk, so a person must sign whatever the policy says |
| `notes.feature` | refuse | P2, P4, P8 | P2: the reviser rewrote scenarios that belong to the scenario writer; P8: findings escalated by the exit rule |
| `notes.app` | refuse | P4 | the tracer |

P4 fails on all four files because of the tracer's false alarms: most of the 29 advisory findings on the feature are the tracer asking for a source to say an element's ID or a state's name. P2 is a real signal. The reviser may today edit a scenario it was given a finding on, which defeats the independence of the scenario writer.

## 4. Measured

These figures come from the run log of the copy (`claude-code` provider; cost at the pinned API prices).

| Role | Model | Calls | Cached | Cost |
|---|---|---|---|---|
| `irWriter` | Opus | 7 | 0 | $1.913 |
| `irReviser` | Opus | 38 | 1 | $6.552 |
| `scenarioWriter` | Opus | 1 | 0 | $0.300 |
| `highRiskReviewer` | Fable | 11 | 9 | $0.892 |
| `implementerProxy` (probe) | Haiku | 188 | 94 | $0.646 |
| `verifier` (rule and trace) | Haiku | 1,730 | 1,307 | $0.249 |
| **E0, the IR side** | | **1,975** | **1,411** | **$10.55** |

| File | Calls | Cost | G2 runs | Revisions | Command time |
|---|---|---|---|---|---|
| `notes.domain` | 389 | $1.26 | 19 | 12 | 26 min |
| `notes.note-store` | 706 | $5.02 | 19 | 18 | 58 min |
| `notes.feature` | 780 | $2.24 | 8 | 4 | 53 min (scenarios included) |
| `notes.app` | 90 | $0.005 | 2 | 0 | 1 min |

- The reviser costs most: $0.17 a call on average and up to about $0.40 on the port. On the port it was called 18 times, because nothing stopped the loop.
- G0 ran six times on the copy (2.2 hours in all), because each prompt change alters the fingerprint. The last run cost $0.77. All the runs together came to about $5.3, estimated: only the last report is kept.
- Command time is 4.7 h in all, 2.2 h of it G0. The four files took 2.3 h of G2, revisions and writing. The owner's time was not measured; most decisions were one reply to one question.
- No budget refused a call, and no rate limit paused the run.

**All real spend of M7**, at API prices, paid through the subscription:

| What | Cost |
|---|---|
| G0 case of the scenario writer (step 4) | $1.66 |
| G0 on E0's copy, six runs | about $5.3 |
| E0, the IR side | $10.55 |
| **M7** | **about $17.5** (plan: $15–25) |

## 5. Table 6.2, recomputed

| Row of 6.2 | Estimated | Measured | Note |
|---|---|---|---|
| `scenario.propose`, Opus | $0.25–0.50 | $0.30 | holds |
| `ir.revise`, Opus | $0.35–0.75 | $0.12–0.40 a call | holds per call; the number of calls is what varies |
| G2, verifier and probe, a round | $0.10–0.15 | $0.015–0.05, plus $0.08 for the high-risk reviewer | lower: Haiku's price and the call cache |
| Typical one-round Change, not high-risk | $1.27 | about $0.75–1.00 | the cost per round was never the risk |

**What the estimates got wrong is the number of rounds, not the cost per round.** With the exit rule a file costs at most three reviews and eight questions before a person decides. That bounds a Change at roughly $2–3 of G2 and revision on a port like this one, and less on a feature. The caps of M8–M10 stay.

## 6. What E0 leaves for later

- **The probe on ports (M9).** Without the exit, the probe kept finding new questions on a port, about seven cycles and 15 or more questions. Most were good questions about concurrency and failure, but a port's contract can be refined forever. The exit stops the loop, but it hands the owner a dozen questions at once. M9 should measure whether the probe can tell a missing promise apart from one the pack or the module owns.
- **The tracer (M9).** Its false alarms make P4 fail on every file, so the policy cannot attest anything until they are fixed.
- **Scenarios and the reviser (M8).** P2 shows the reviser editing the scenario writer's scenarios. Either the reviser asks the scenario writer, or such a finding goes to a person.
- **The probe's blind scenarios.** The probe is given scenarios without their expectations, on purpose, but its prompt does not say so, and it asked about it once. One sentence in `prompts/probe.md` will do, at the next prompt change, since each change costs a G0 run.
- **The sample's code and §18.** The sample's code was re-stamped, not rewritten. Its single-line inputs follow the line-break rule only once they are next generated (M10).
- **G0 variance.** One case failed once from scenario variance and passed when run again. §9 made the scenario plumbing repair itself. The case floors held.
- **The disk.** The machine's disk filled during a G0 run (old temp folders of the tests). The tests now clean up their temp folders (2daf3e9).

## 7. Then

E0's four files are frozen, so M8's E1 can start: it runs the same probe and reviser, now with the exit rule and a complete view. The parallel streams of `docs/parallel.md` integrate onto `integration` as that file says.
