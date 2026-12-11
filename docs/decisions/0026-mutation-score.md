# 0026 G2 measures the scenarios by mutation

2026-12-11 · proposed at M3 · the developer asked for it in M3

**Context.** Models write all the logic and the tests replay the vectors of the scenarios. A branch no scenario reaches is checked by nothing.

**Decision.** G2 layer 1, on a feature IR that is otherwise sound, changes the IR one small step at a time and runs the scenarios on each changed copy with the reference interpreter. No model is called.

- **Changes.** Per transition of a screen: remove it, negate its guard, remove its guard, lead it to another state, drop one assignment, drop one effect. Per boolean derived value: negate it. Per `check` step of a use case: remove it.
- **Caught.** A scenario fails on the changed IR, or records something else than on the IR. The second counts because the generated tests compare every record.
- **Left out.** A changed IR that cannot run at all.
- **Result.** Every change nobody notices is a warning on the element and a line in the approval packet. Below `limits.mutationScore` (default 0.8) layer 1 fails.

**Limits.** Some changes are equivalent (leading a transition that closes the screen to another state changes nothing a user or a test can see) and still count against the score. Use case steps other than `check`, the domain IR and the port IR are not changed: they have no scenarios of their own.

**On the sample.** 59 changes, 52 caught (88%). The 7 that are not: four assignments that clear `failure`, two transitions that close the editor, and the validation of an edited note.
