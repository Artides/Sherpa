# 0181 A person never edits the IR; a rename is a spec flow the engine makes

2026-12-15 · branch `sherpa/followup` · S1-18 of `docs/followup/plan.md` (owner decision T9; IDE plan §0.4 point 9). Replaces the direct edit of 0170 (`ir.edit`, flow A's entry `ir-edit`) and the direct rename of M15 (`ir.rename`).

**Decision.**

- **Engine-only** (owner, 2026-12-15, asked under S1-18): `ir.edit` and `ir.rename` are no longer RPC methods or CLI commands. The engine keeps the code as internal functions for its own steps and for tests; no person reaches it. An IR change is always the result of a flow (spec: the IR writer, the reviser, a refactor; code: the backport).
- **Flow A's draft entry** is renamed `drafts`: drafts the engine wrote (a creation from the IR writer's files, `flow create --irs`), not a person's edit.
- **A refactor is a spec flow:** `flow.start {mode: spec, ir, refactor: {kind: rename, element, to, derived?}}`. The engine's IR step `refactor` makes it with no model call: in a copy of `.sherpa`, a new version of the IR and of each frozen file that names a renamed element, the requirements moved to the new version, then the renames by recorded operations (`by: rename`), each tried first by the rename's own check. The result is brought in by one journaled swap with the flow's record first (0180), so the step is resumable. Then Verify, the Result packet, the one green light and G4, as for any spec flow.
- **The level** of each new version: major when a renamed element is, or is named by, what the file provides (`provides`), since a minor version keeps what it provided (`version/minor`); otherwise minor. If the trial still finds a minor version that no longer keeps what it provided, every new version is major.
- **Derived names:** the other top-level IDs of the IR that hold the element's name as a whole part (`NoteEdit` in `NoteEditModel` or `noteEditTapped`, not in `NoteEditing`), with the part renamed and the case kept. `flow.preview` lists them; the person ticks some (`derived`); a name not offered is refused (`rename/not-derived`).
- **`flow.preview {ir, refactor}`** (a read): the versions the refactor would open, every value it changes, the prose that names the element (told, not changed), and the derived names. It is made in a copy and writes nothing. A refusal comes before any flow opens: `flow.start` tries the same refactor first.
- **Locked scenarios:** a scenario a person approved stays locked when it differs from its approved text only by the open refactor's renames (as written in that file: `Note`, or `domain.Note` in a file that requires it). The Result packet shows the change; the green light approves it.
- **Refusals** (exit 5, `data.rule`): `rename/collision`, `rename/ambiguous`, `rename/not-element`, `rename/name`, `rename/breaks`, `rename/not-derived`, `rename/draft` (a file it would open is already a draft of another change). `rename/frozen` and `rename/frozen-dependent` no longer reach a person: the refactor opens those versions itself.

**Not decided here.** `ir.bump` stays a method: the IDE no longer offers it (§0.4 point 9), and a bumped draft can only go through a flow. Whether to remove it too is for the owner. Quick-fixes as spec flows (T9) have no engine fix kind yet: no quick-fix exists in the engine to turn into one.

**Tested.** `test/refactor.test.ts` (no method and no command for a person's edit or rename; the preview's versions, values, prose and derived names, and that it writes nothing; its refusals; a refused refactor opens no flow; an accepted one renamed with no model call, then to done); `test/resume.test.ts` (the refactor flow stopped at each of its writes resumes to the same end).

**IDE impact.** RQ-51: delete the edit and rename client code; the rename dialog calls `flow.preview`, then `flow.start {refactor}`.
