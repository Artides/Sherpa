# 0106 A G0 case copy carries the measuring project's signers

2026-12-13 · integration · fixes a fault of the eval harness (M9's G0 by group, 0077).

**Context.** The engine's golden cases start from the repository's `examples/notes` (`casesDirs`, `src/core/eval/run.ts`). The working copy of a case already takes the measuring project's `config.yaml`, `rules` and `packs`, but not its signers. The repository's sample has no `approvers` and no `ratified.yaml`, so in the copy the brief's G1 approval from before M6a counts for nothing. The `write` case (`notes-write-golden`) then stopped with "the brief notes has not passed G1". This happened in the first G0 run of the integration on a copy, after the nine other cases had passed.

**Decision.** `workingCopy` also takes `approvers` and `ratified.yaml` from the measuring project. Who may approve belongs to that project, as its models and packs do. A ratification counts only for records whose hashes it lists, so it gives no record that it did not already cover.

Also fixed: the text output of `sherpa eval` read `found` on every label. The `revise` case's labels have no `found` field, so the output stopped with "Cannot read properties of undefined" after the report had already been written.
