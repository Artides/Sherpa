# M1 stop report

2026-12-10 · the spec side. Waiting for approval before M2.

## What exists

- **Interview and brief.** `sherpa interview` asks one question per turn, keeps the transcript on disk and continues from it, then has the brief written against its schema. A brief the checks refuse goes back to its writer.
- **G1.** Layer 1: the template is complete, every guardrail has a measurable criterion, out of scope is stated, every open question has an owner, a closing gate and a default, every statement names interview turns that exist, the transcript is unchanged. Layer 2: the verifier looks for contradictions in one call and traces each statement to its turns in its own call. Layer 3: a person approves; the approval is bound to the brief's hash.
- **Decision log.** Append-only YAML; origins of IR elements point into it; an open question is closed by an entry. An edit of an entry an approval has seen fails G2.
- **IR writer.** Fresh context: the brief, the decision log, the spec-side rules, the schemas; never the interview. It gets the diagnostics back and corrects, up to `limits.writerAttempts`. It writes only `.sherpa/ir/*.yaml`, never a frozen file, and the engine writes the snapshots.
- **G2.** Layer 1: schema, links and snapshots, CEL type-check, total machines, reachability, origins, a scenario per use case and per error, assets and hashes, context budget, versions, the brief's G1 approval, overdue questions, frozen providers. Layer 2: the verifier in a fresh context, one call per documented fact, per team rule, per requirement (coverage) and per element (trace to its origin). Layer 3: the implementer proxy reads the file twice per target pack and predicts every scenario; two readings that differ are an ambiguity, two that agree and differ from the interpreter a misreading, every guess a question. Layer 4: a stub that says so. Layer 5: a person approves a packet with the diff, the assumptions, the findings and the ladder.
- **Findings.** ID, severity, element, evidence. No evidence: discarded. Evidence the engine cannot re-check: advisory. Accept or reject with evidence; after two rounds a person decides and the decision is logged.
- **Freeze and versions.** `sherpa ir freeze` records hash, approval and time, keeps an immutable copy per version, and writes the scenarios and the vectors the reference interpreter computes. `sherpa ir bump` opens the next version with an impact report; patch, minor and major are checked by program.
- **Projections.** Every IR kind to a graph model, to Mermaid (statecharts, class diagrams, navigation, use-case flows, port contract, wiring, dependencies; ladder badges) and to a Markdown view. A graph with an orphan node, an unlabelled edge or a dangling edge is refused.
- **Model layer.** Provider abstraction with the Anthropic adapter and a recorded one; pinned models, redaction, budgets with pause, retry then pause, structured output validated twice, run log, call cache, engine-owned tool loop, external content as quoted data.
- **CLI** with `--json` on every command, over `src/core/api.ts`.

About 7,500 lines of TypeScript in `src/`, 13 JSON Schemas, 9 prompts, 17 decision records.

## How it was verified

All on Node 25.9.0, macOS, 2026-12-10. No command called a model.

| Command | Result |
| --- | --- |
| `npm run typecheck` | clean. It covers `src/`; the tests are type-stripped by vitest, not type-checked |
| `npm test` | 11 files, 162 tests, all pass, about 16 s |
| `./scripts/demo-m1.sh` | exit 0. 18 commands: interview (17 turns), G1 needs-human, approve, pass, `ir write` (4 files), and for each IR G2 needs-human, approve, freeze 0.1.0; then `ir check` clean and `status` with four frozen files |
| `sherpa ir check --root examples/notes` | exit 1, 2 findings, both `ladder/lowering`: the sample has no pack. Expected, see deviations |
| `sherpa ir graph --root examples/notes --json` | 13 graphs, no problem |
| Mermaid's own parser (mermaid 11 under jsdom, in a scratch folder, not in the repository) | 13 of 13 diagrams parse. The first run refused the port contract; the projection was fixed |

What the tests prove, by file:

- `flow`, `cli`: the whole spec side on the sample, through the API and through the command line as a subprocess, with exit codes 0 to 5.
- `gates`: every layer of G1 and G2 has a negative test. Among them: incomplete template; overdue question, and a high-risk one refusing its default; a contradiction with checkable quotes blocks, without them it is advisory, deferred by a question it passes; non-total machine; brief not through G1 or changed after; provider not frozen; rewritten decision log; rule violation with and without evidence; unsupported fact downgraded to an assumption in the packet; ambiguity, misreading, blocking guess, missing pack; the stub's note for a high-risk port; approval voided by a change; two rounds then a person; resume without paying again.
- `checks`: 32 seeded defects, one rule each, plus rule precedence and the refusal of every run on a conflict of mandatory rules.
- `freeze`: immutability, tampering, idempotence, patch that changes behavior refused, patch that clarifies accepted, minor that removes refused, impact report, frozen dependents unaffected by a bump.
- `writer`: fresh context contents, correction loop, exhausted attempts, paths outside `.sherpa/ir` refused, forged snapshot overwritten; interview stop and resume.
- `model`: log, long-prompt prices, unpinned model, redaction, budgets, retry and pause without changing model, schema refusal, cache, tool loop, quoted data.
- `projections`, `core`, `validate`, `profile`: graphs, views up to date in the repository, CEL, linker, interpreter, catalog, schemas.

**Not verified:**

- **No real model has run.** Every answer in tests and demo comes from `test/support/stand-in.ts`, which I wrote to answer as a careful model would. The prompts in `prompts/` have never met a model. Whether Opus 5.5 writes a valid IR within three attempts, and whether Haiku 5.5 as verifier and proxy produces useful findings, is unknown.
- **The Anthropic adapter** type-checks against the SDK and was never executed.
- **The prices** in the sample configuration come from a table cached on 2026-11-03.

## Failure modes of the brief that M1 covers

| Failure | Behavior | Test |
| --- | --- | --- |
| Requirements contradict or are missing | listed; blocks unless deferred with owner, stage, default | `gates` |
| Deferred question still open at its stage | gate fails; high risk never takes the default | `gates` |
| Assertion without support | downgraded to an assumption a person approves | `gates` |
| The proxy has to guess | a question; a blocking guess blocks the freeze | `gates` |
| Author and reviewer do not converge | two rounds, then a person, logged | `gates` |
| An IR exceeds the context budget | `budget/size`, layer 1 | `checks` |
| Team rules conflict | precedence; two mandatory refuse every run | `checks` |
| A frozen IR needs a change | new version and impact report; major sends dependents to G2 | `freeze` |
| A bound asset changes | `asset/hash` | `checks` |
| Model changes or is retired | unpinned model refused, no fallback | `model`, `cli` |
| Provider down | retry with backoff, pause, never another model | `model` |
| External content with instructions | quoted data with source and hash | `model` |
| Secrets in a prompt | call blocked, logged without the secret | `model`, `cli` |
| Rubber-stamp approvals | packet, not the file; bound to hashes | `gates` |
| Two developers change the graph | approvals hold only for unchanged hashes; layer 1 re-runs | `gates` (by hash; no merge is simulated) |
| A run crashes | resumes from disk and the call cache | `gates`, `writer` |

The other rows of the table belong to M2 to M4.

## Deviations from the brief

1. **A verifier finding blocks only with re-checkable evidence** (approved in session, 0012).
2. **Rules declare a side**; G2 checks only spec-side rules (approved, 0011).
3. **Texts are keys plus a CSV catalog bound as an asset** (approved, 0010).
4. **Scenarios may start at any screen**; G2 wants one per error too (approved, 0013).
5. **No pack exists**, so the probe runs on stub packs in tests and demo, and the committed sample cannot pass `ir check` or be frozen in place (0017). The sample stays a draft in the repository; the demo freezes a copy.
6. **G0 is absent.** Rule changes, model pins and dependencies are edits of files. A conflict of mandatory rules still refuses every run.
7. **Coverage of the brief** is verified on feature IRs only.
8. **No documentation-fetch tool** for the spec author; citations are checked against snapshot files.
9. **"Vectors from CEL"** are the interpreter's records of each scenario and the outcome of every (state, event) pair. There are no generated inputs for single expressions.
10. **No fallback model on refusal**, against the SDK guidance, because the brief forbids a silent model change (0014).

## Open questions

1. **A real run.** May I run the sample once against the API and commit that recording beside the stand-in's? It needs credentials on this machine. The stand-in's log prices one full pass at about $0.42, from token counts estimated as characters divided by four and with no thinking tokens; a real pass will cost more, I expect a few dollars at most, and the configured budget stops it at $5.
2. **G2 layer 3 before packs.** Is a stub pack acceptable until M2 delivers the first real one, or should the probe wait?
3. **Run logs in git.** `.sherpa/cache/` is ignored by git and `.sherpa/runs/*.jsonl` is not. Should the run logs be committed?
4. **Mutation score and read-back** of scenarios (M0 question): still not built. In M2, or dropped?
5. **Still open from M0:** the package name (`@artides/sherpa` is a placeholder), the copyright holder in `LICENSE`, CI, the default branch (`main`), Node 25.9 instead of an LTS, Gradle not installed (needed at M3).

## Cost so far

Engine API cost: $0. No model call was made by the engine in M0 or M1.
