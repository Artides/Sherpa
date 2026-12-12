# 0058 G0 measures the scenario writer: a defect seeded where it cannot look

2026-12-12 · M7 · `docs/m7/study-m7.md` §5 step 4. Follows 0055 (the scenario writer) and 0057 (P7 asks for a G0 case per judge).

**Decision.**

- **The case kind `scenario`** and the case `evals/cases/notes-scenario-blind.yaml`. A new version of the sample's feature is opened, its scenarios are taken away, and one defect is seeded in a use-case step, which the writer's context never holds: `createNote` no longer checks the draft against the invariants of `Note`. The writer proposes; a program runs what it proposed on the seeded draft and on the feature as it was frozen.
  - `recall`: a proposed scenario fails on the seeded draft and passes on the feature as frozen (floor 1).
  - `valid`: the share of what the writer returned that passes on the feature as frozen; a scenario the schema refused counts as not valid (floor 0.5).
  - `coverage`: the share of use cases and errors a valid scenario covers (no floor).
  - Summary: `scenarioRecall`, `scenarioValid`, with tolerances 0.34 and 0.2 against the baseline.
- **A scenario the IR schema refuses is refused alone** by `scenario propose`, with the schema's message; the file is never written in a form that does not load. The first real run wrote one (an ID with dashes from Sonnet, a title over 80 characters from Opus) and the case crashed. The limits are said in the output schema's descriptions and not enforced there: one long title would otherwise fail the whole answer.
- **How a value is written** is now in the scenario writer's prompt: maps with quoted field names, never a type name before braces. No prompt said it; the IR writer had the sample's scenarios to copy, the scenario writer of a new feature has none. Before the rule, 12 of Opus's 14 failing scenarios failed on `domain.Note{...}` alone.

**Measured** (2026-12-12, provider `claude-code`, cost at API prices; copies of the sample in the session's scratch space, no baseline accepted):

| Run | Model | Proposed | Recall | Valid | Coverage | Cost |
|---|---|---|---|---|---|---|
| 1 | Opus 5.5 | — | crashed after the call (title over 80) | | | $0.365 |
| 1 | Sonnet 5.5 | — | crashed after the call (IDs with dashes) | | | $0.153 |
| 2 | Opus 5.5 | 16 | 1 | 0.125 | 0.5 | $0.427 |
| 2 | Sonnet 5.5 | 13 | 1 | 0.692 | 1 | $0.167 |
| 3, value rule | **Opus 5.5** | 12 | **1** | **1** | **1** | $0.375 |
| 3, value rule | Sonnet 5.5 | 14 | 1 | 0.857 | 1 | $0.168 |

Total $1.655 against "about $1" in the study: two runs were lost to the engine's bugs above, not to the models. Both models caught the seeded defect with a scenario on a blank title, which the brief states and the steps no longer checked. Sonnet's two invalid scenarios of run 3 are on archiving: they give no answer for the list the feature reads again after an archive. The writer cannot know that call, by design; such a disagreement goes to G2 and the reviser, which is where it belongs.

**What stays.** The scenario writer stays on Opus in the sample's config: on run 3 it is the one with nothing invalid, at about twice Sonnet's cost for one call per feature. The case is not in the sample's accepted baseline: a new baseline needs the owner's signature (real signatures are the final follow-up), so P7 reports the scenario writer's case as not in the baseline until then.

**Limits.** One seeded defect, one run per model: a sample, not a rate. Recall is 0 or 1 per case.

**Addendum, same day: a seeded case opens a minor version.** The cases `revise` and `scenario` opened a patch version of the frozen feature. A seeded defect changes behavior, so once it is fixed the vectors differ from the frozen version's and `version/patch` refuses the draft: the first real run of `notes-revise-seeded` (E0's G0, $0.204) scored `clean: 0` for that reason alone, after a correct patch and a correct rejection. The stand-in had hidden it, and a test counted on it. Both cases now open a minor version.

**Addendum: cost is compared over the common cases.** The first full suite with the new cases (E0's copy, $0.937) passed every floor and failed only on `costPerIr rose from $0.027 to $0.129`: the mean now held two cases on Opus that the baseline did not have. A regression of cost is now measured over the cases both runs have (here $0.0268 then, $0.0345 now, inside the 50% tolerance); a new case's cost is the new baseline's to record.
