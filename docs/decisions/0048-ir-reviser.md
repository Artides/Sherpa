# 0048 The reviser answers findings with operations on elements, a rejection a program checks, or a question

2026-12-12 · M6a · R3 of the bilateral brief (`docs/review/6-spec-brief.md`, "The reviser and the author loop")

**Context.** The findings of G2 were answered by editing the IR outside the engine. Since 0047 a draft must be the end of its operation log, so an answer has to be an engine operation.

**Decision.**

- **A new pinned role, `irReviser`** (`prompts/ir-reviser.md`), configured in the sample with the model of the writer. `sherpa ir revise <ir>` gives it the draft (with the interface snapshots the engine copied into it), the decision log of the file, `.sherpa/conventions.yaml` when the project has one, and the open findings of G2 with their evidence. Never code, never a path under `generated/` or `native/`.
- **Operations addressed by element**, `{file, op, at, yaml}`. `at` is a path of keys and element IDs from the top of the file (`screens/NoteList/view/nodes/loadError`; a key with no ID, such as `risk`, by its name), as the study proposed for parts without an ID. `op` is `replace` (which may add a missing key), `add` (to the end of a list) or `remove`. A program resolves each address, applies the operations in order, and records each one in the operation log as a `set` operation with the patch as the reviser returned it, so the replay goes through it.
- **All or none.** An operation on another file than the draft, on a frozen file, or at an address that names nothing refuses every operation of the answer; the draft is left as it was.
- **Three exits per finding.** `patch`: the finding is accepted, after the operations. `reject`: accepted only when its quote is found, character for character, in the revised draft, the decision log or the conventions; otherwise the finding stays open and the refusal is reported. `needs-intent`: a question with two to four options and a default among them, written to `.sherpa/questions/<ir>.yaml`; allowed from the first round; the finding stays open.
- **Its G0 case**, `evals/cases/notes-revise-seeded.yaml`, of a new kind `revise`: a new version of the feature is opened, the defect of `notes-verifier-labels` is seeded and recorded as an operation, and two findings are handed over, the real one (loadError lost its retry) and a false one (storageNotice keeps its dismiss action). It measures `agreement` (the expected exit per finding), `fixed` (element addresses that must hold after the revision) and `clean` (no refused operation, no error of the deterministic checks, a replay that gives the same bytes). G0 summarises `reviseAgreement` and `reviseFixed` and treats a fall like the other numbers.

**What is not built yet, and why.** Locked scenarios (M7) and the bounds of a Change (M8) do not exist yet, so the refusals that depend on them are not there. `ir write` one file at a time, repairing through the reviser from its second attempt, is M7's. The answers to `needs-intent` are signed answers of a person, M6b. A rejection is checked by the presence of its quote, not by whether the quote proves the point; that is for the judges of G2 to weigh.

**Consequence.** Adding the role and its prompt changes what G0 watches: the accepted baseline no longer covers the configuration, and a real run on the sample stops at G0 until an owner runs `sherpa eval` and accepts the result. The baseline needed an owner's signature anyway (0046).

**Rejected.** Patches by line or by text: they break on any reformatting and cannot be refused by element. A reviser that returns the whole file, as the writer does: it could change anything, and a review could not tell what it touched.
