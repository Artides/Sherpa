# 0002: Flow B saves the edit before it starts, and keeps it on disk until the Result

**Status:** accepted, 2026-12-14 (I0). Asked by the plan, section 3.3.

## Context

Without `worktree`, `flow.start {mode: "code"}` does not apply the diff it is given: it keeps it
(`.sherpa/changes/CH-n/diff.patch`) to know the files and the IR the edit touches and to show the diff reader, and the
checks read the bytes on disk (`src/core/change/change.ts`, `src/core/backport/loop.ts`, `src/core/backport/code.ts`;
`test/ide-client.test.ts` writes the file, then starts the flow; `docs/sherpa.md` §6.4, `docs/ide-guide.md` §3). Diff paths
are relative to the target's root (the pack's `root`, by default `generated/<target>`), with or without `a/` and `b/`. With
`worktree`, the engine makes the worktree from `HEAD` and applies the diff there with `git apply --directory=<root>`.

## Decision

1. The editor saves the person's edit (explicit Save only) before the IDE builds the diff and calls `flow.start`.
2. The diff sent is built from the IDE's snapshot of the file taken when the person unlocked it (plan 7.6) against the saved
   bytes, with paths relative to the target's root. The diff shown is the diff sent, byte for byte (I5 negative test).
3. While a code flow of that target is open and before its Result, the files of its diff are read-only in the editor, with
   the reason ("the code flow CH-n reads these bytes").
4. Worktree mode is offered only when the target's generated folder has no uncommitted changes (the worktree starts from
   `HEAD`); otherwise it is disabled with that reason. A worktree flow is served by a second `sherpa serve --root
   <worktree>` and a second connection (plan 3.13, follow-up F-06).

## Alternatives refused

- **Send the diff and let the engine apply it** (as with `worktree`): the engine does not do it on the main tree; the checks
  would read the old bytes.
- **Diff against `HEAD`**: after an uncommitted `generate`, `HEAD` is not what the engine wrote; the diff would carry the
  engine's own changes as the person's.
