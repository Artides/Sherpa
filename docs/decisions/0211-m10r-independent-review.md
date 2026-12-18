# 0211: an independent review of every milestone, M10R, before acceptance

**Status:** taken by the owner, 2026-12-18. Changes plan §5 (a new milestone M10R between M10 and M11, and its section §5.1) and §8 (risk G-9).

## Context

By M9 the same agents had written the specification, the code and the tests of every area. The reports were honest about their gaps, yet some items moved from milestone to milestone without a named owner: the pack rules on imports, dependencies, declared facts and hosted view tests (FS-PACK-22, -23, -39, -41), the walk tests in generated code (FS-GEN-28), and principles with no annotated test. With no oracle (risk G-9), a wrong rule can be implemented and tested faithfully, and a single reviewer of the whole engine would spread its attention too thin to see it.

## Decision

Before the acceptance (M11), and after the reference app and shadow run 2 (M10), the engine is reviewed in milestone **M10R**, as plan §5.1 describes:

1. **Parallel explorers**, one per scope (eleven scopes, R1–R11), each a fresh session, read-only, reading only its specification files, code, tests and reports.
2. **A cross-reference agent**, a senior software architect by role, verifies and merges their findings, looks at the seams between areas, and sorts each finding into a fix or an owner question.
3. **Everything doubtful or controversial goes to the owner, with a recommendation.** This holds also when a reviewer finds a better practice that contradicts a decision already taken: improving is always welcome, and the owner decides.
4. The fixes follow, each with a test, until the exit criteria of §5.1 hold.

The review packet is the stop before M11 that decision 0210 foresaw; the readings of M8, SP-D, M9 and M10 are reviewed in it.

## Alternatives refused

- **One reviewer for the whole engine:** its attention would be diluted over about 100,000 lines and seventeen specification files.
- **Reviewing after M11:** the one real run would be spent on an unreviewed engine, and the acceptance given on it.
- **The implementing session reviewing itself:** it would share the blind spots of what it wrote.

## Consequences

- One more stop for the owner (ten in all), and about 4–7 session-days plus the fixes.
- No reviewer changes the project; only phase 4 does, after the owner's answers.
- No real model call and no real Xcode or Gradle run in M10R.
