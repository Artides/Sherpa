# 0001 Restart from zero

2026-12-10 · accepted

The implementation restarts on `develop` from a root commit that holds only `docs/prior-state.md`. Nothing of the earlier Python engine, its IR, schemas, names or designs is reused, apart from the name sherpa. Where an idea of the earlier project returns, it returns as an approved answer to a question of `docs/prior-state.md`, part 2.

Approved so far (2026-12-10, by the repository owner in session):

- The view of a screen is a semantic tree in the IR (question 6). See 0003.
- The core contains a reference interpreter of the IR's state machines (question 9). See 0004.
- The license is MIT.
- The npm name is undecided. `@artides/sherpa` is a placeholder and the package is `private`.

Rejected alternatives: porting the Python engine to TypeScript (forbidden by the brief); keeping the old history under the new root (the bundle keeps it outside the repository).
