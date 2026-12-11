# 0030 Drift is a tree that changed while no input did

2026-12-11 · proposed at M4

**Context.** "A hand edit in `generated/` fails G4", "blocked and reverted, the change must go through the IR". But code also differs from what the engine would write when an input changed and nobody ran `generate` yet, and that must not block a commit of the IR change itself.

**Decision.** `sherpa drift` tells five states apart, per file:

| State | Means | Blocks |
|---|---|---|
| `edited` | the bytes are not the ones the lock records | yes |
| `missing` | the lock records the file and it is gone | yes |
| `unknown` | a file in the generated tree the engine never wrote | yes |
| `stale` | an input changed, or the file was never generated: `sherpa generate` settles it | no |
| `stub` | a model has not written the unit yet | no |

A file the lock records for an IR that is under revision (no frozen copy matches the plan) is `stale`, not `unknown`. Build output (`build`, `DerivedData`, dot-directories) is not looked at.

`sherpa drift --restore` puts back what needs no model: template and data units are written again, a model unit is taken from the cache when the cached content has the hash the lock records. Anything else is left and named. `sherpa hook install` writes a git pre-commit hook that runs the check and refuses the commit on the three blocking states; G4 layer 1 fails on all five, because a gate on stale code would say nothing about the code.

**Limits.** The hook is a local file a person can skip (`--no-verify`); G4 is the check that cannot be skipped. A model unit with an empty cache cannot be restored without a model call: `generate` writes it again, and the lock decides whether the result is the same.
