# 0054 Durations, lead time and what people did in the metrics; triage before repair; a timeout per role

2026-12-12 · M6b · `docs/m6/study-m6b.md` §1.7. Extends 0034 (metrics) and 0021 (the implementer's loop).

**Context.** The run log had no time for a gate or for generating, so nobody could tell where the hours went or how long the pipeline waited for people. The repair loop spent its attempts before it looked at what failed: a build broken outside the units a model may write cost three implementer and two escalation attempts for nothing. And a provider call could take as long as the provider's own default (600 s) whatever the role.

**Decision.**

- **Durations.** `gate` events carry `durationMs` (wall clock, `performance.now`, never the clock the run reads, which tests stop) for `gate run`, `gate packet` and `gate approve`; `generate` events carry it per IR. A gate event with a packet carries its hash, `packetHash`.
- **Lead time.** `metrics` gives, per signed approval of a person, the time from the first gate run that ended in `needs-human` with the same packet (gate, artifact, packet hash) to the approval: count, median, maximum, and each item. An approval with no such run in the logs is left out.
- **What people did.** `metrics` counts decisions (signed approvals of people, never a policy's) and interactions (signed answers of 0052: a question closed or reopened, a finding decided, a decision added), in all and by log; per IR, the decisions on it and the answers that close or reopen one of its findings or questions. One run alone counts the approvals made in it.
- **Triage before repair.** When the format, the linter or the build fails, every problem names a file, and none of those files is a unit the models of this IR write, the IR is `needs-human` with `triage: {stage, files}`, and no attempt is spent. Test failures are not triaged: a test is written by a template, and its failure usually lies in a model's unit. A problem with no file lets the repair go on: nothing says it cannot help.
- **Timeouts.** `roles.<role>.timeoutMs` (optional, at least 1 s) is passed to the provider with the call (`claude-code` kills its command, `openai-compatible` aborts the request) and enforced by the runner: past it the call is refused with the reason `timeout` and not tried again, since the same call would take as long. Without it, the providers' defaults hold. The timeout is not part of the prompt hash: changing it does not void the call cache.

**What was checked.** A build error in `Package.swift` sends the domain to a person with no repair call and is counted as `needsHuman`; a call that never answers is refused after the role's second, tried once, with `refused`/`timeout` in the run log; the sample's metrics show durations of G2 and of generation per IR, lead times for every approval made through a packet, and decisions per IR.

**The incident of step 1.** Regenerating the sample in a copy that kept another machine's simulator and Gradle values made the checks fail for reasons outside the code, and the repair loop called two models (about $0.094 at API prices, through a subscription; nothing written to the repository). Triage would have stopped it only if the errors named files outside the units; a destination or toolchain error names none. Telling an environment failure apart is left to M7's environment check (the adapter's `doctor`), noted in the report.

**Limits.** Per run, interactions are not counted: answers are not run events (they happen outside a run). The lead time counts only waits whose packet was shown through `gate run` or `gate packet`; a person who approves a packet computed elsewhere has no start.
