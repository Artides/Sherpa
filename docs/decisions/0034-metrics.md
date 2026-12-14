# 0034 Metrics are a reading of the run log

2026-12-11 · proposed at M4

**Context.** A cost and metrics report, with provenance and cost in the run log.

**Decision.** The run log (`.sherpa/runs/<run>.jsonl`) gains three kinds of entry beside the model calls: `gate` (gate, artifact, status, the findings with their severity), `generate` (target, per IR: units written, attempts, first pass or not, tests) and `approval`. `sherpa metrics [--run <run>]` adds them up and stores nothing: totals, cost by role, model, provider, gate and kind of work, stops, first-pass and test pass rate per target, what each gate decided, cost and findings per IR, and per target the units by writer and state, drift, the model that wrote each unit and the G3 approvals. `sherpa status` carries the per-target part and the last G4 of each composition.

**Cost.** Through the `claude-code` provider nothing is billed per call; the cost in the log is what the same tokens would cost on the API at the prices in the configuration, and the report says "API-equivalent".

**Limits.** The log is per machine and is not in git, so the report covers the runs of one working copy. Reasoning tokens are counted as the provider reports them.
