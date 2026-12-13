# 0061 G0 measures the diff reader: `notes-diff-questions`

2026-12-13 · M8 · plan §M8 ("a diff with a behavior it does not declare must produce the question that names it; a vague intent must produce at least one question and no scenario"); study §1.7. Extends 0077.

**Decision.**

- **Kind `diff`**, scored by labels as the kinds of 0077 are, and run through `inspect`, so G0's engine in `api.ts` is not touched. `runCase` applies the case's `change.edits` to a generated file of the sample, computes the diff (`backport/diff.ts`, a unified diff with three lines of context), and opens a change with the case's intent. Each edit may name its hunk. `inspectG2` hands `diff` to `eval/kinds.ts`.
- **Labels, by program.** `asked`: a question is kept. `cites:<hunk>`: a kept question cites a line of that hunk, within two lines. `scenario`: something the reader returned is written as a scenario or is not in words.
- **The case.** In the iOS editor of the sample, a rename in the code that saves a new note (declared by the intent "Tidy the editor's save code.") and, undeclared, the title emptied when a save fails. It expects `asked` and `cites:titleCleared` present and `scenario` absent; floors recall 1, false alarms 0.
- `CASE_ROLES.diff = [diffReader]`; `ROLE_PROMPTS.diffReader = [diff-reader, ir-semantics]`; the summary adds `diffRecall` (tolerance 0.34) when the suite has the kind.

**What was checked.** With the stand-in reader, the case on a copy of the generated sample scores recall 1, agreement 1, no false alarm.

**Limits.** One case, one seeded behavior: a sample, not a rate. The sample's accepted baseline does not hold the case or the new role until an owner accepts a new one: the integrator's run. A real reader may also ask about the rename; that is not counted against it.
