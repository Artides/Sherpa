# 0110 The Change object: two modes, its base, a branch and a worktree

2026-12-13 · M13 · plan §M13; study m13 §1.1, §3 questions 6, 7, 11.

**Decision.** Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

- A Change is M8's record (`.sherpa/changes/CH-n.yaml`) with fields added: `mode` (code or spec), `base` (the frozen IRs by hash, and in git the base branch and its commit), `branch`, `worktree`, `route`, `ladder`, `token`, `verify`, `result`, `shown`, `voided`, `made`. Statuses added: `token`, `result`, `behind`, `done`.
- Code mode opens from a diff and tries the token rung first, by program (0112). Spec mode opens on a frozen feature with no diff: the loop without the reader and without the checks on code; Verify makes it ready (0113).
- `branch` makes `change/CH-n`; `worktree` makes a git worktree on that branch, applies the edit there, and the Change lives in it.
- A Change is `behind` when a frozen IR it did not freeze itself moves, or, when it has a branch, its base branch's head moves. Behind voids the Behavior signatures and the Result approvals (their files go to `.sherpa/changes/CH-n/voided/`), and every step but status and rebase refuses with `ChangeBehind`. `changeRebase` takes the new base and sends the Change back to the first decision it lost.
- `changeReady` (the plan's `ready`) ends at status `done`; M8's loop exit keeps the name `ready`.

**Limits.** No merge of the branch: the person merges. A worktree is not removed by the engine.
