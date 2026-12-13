# 0105 View tests by target: Android on, iOS off until a pack can read SwiftUI's tree

2026-12-13 · integration · amends 0100 and M14 question 3 (`docs/m14/study-m14.md` §3). The owner chose the option below.

> **Amended by 0140 q8 and 0148 (M16).** iOS view tests are to become hosted unit tests in a generated test host, turned on only after 0105's five seeded defects are measured there. M16 did not run that measure (0148), so iOS stays off as this decision left it.

**Context.** M14 wrote both packs' view test templates without running them (0100, Limits). At integration they ran on the sample:

- **Android.** Once a type error of the template was fixed (`key(it.jsonObject)`), the Compose rule under Robolectric reads the semantics tree. There are 12 scenarios, 56 steps, and every tree is the one the IR says.
- **iOS.** A `UIHostingController` in a unit test of the Swift package reads an empty tree at every step. With no app and no window scene, SwiftUI builds no accessibility elements. Neither spinning the run loop nor enabling automation through `libAccessibility` (a private API, tried on a copy only) changed that.

**Decision.**

- `viewTests` in the configuration is `true` for every target, or the list of the targets that have view tests (`viewTestsOn`).
- The sample sets `viewTests: [android]`. Its Android plan gains `ViewTests.kt` and `views.json`, and G3 compares the trees. Its iOS plan is the one it had.
- Both packs are 0.2.0. Android's feature build adds, only when view tests are on, the Compose test rule, its manifest and Robolectric 4.18.1, all on the dependency allowlist, and reads the app's resources in unit tests.
- **Next for iOS:** M14's alternative, XCUITest on the host app (0041), which reads the real tree while assistive technology is active. It is slower, and it brings the host app into G3. It is tried before iOS is turned on, and the owner hears the result first.

**Also changed in both templates.**
- The view test no longer asserts the tree itself. The engine compares it at G3 and names the rule (0100). An assertion in the test would turn every defect into a plain failed test and hide the rule.
- Android reads a node's label as assistive technology does: its content description, else its own text, else the texts of the untagged children it merges, as a button reads its label. A text field reads only its label, not its supporting text.
- Before these fixes, 164 false `view/label` findings appeared on the clean sample.

**Measure (step 3, Android, on a copy).** Five defects were seeded one at a time into the generated `NoteListScreen.kt`, then the view tests ran under Gradle and the engine compared the trees:

| Seeded defect | Found as |
|---|---|
| none (the clean screen) | nothing |
| add hidden when there are notes | `view/hidden` ×20 |
| archive label "Delete …" | `view/label` ×20 |
| retry without its tag | `view/missing` ×2 (+ `view/label` ×2: its text merges into the notice) |
| archive before open in the row | `view/order` ×20 |
| open always disabled | `view/enabled` ×20 |

That is 5 of 5, against a target of at least 4. There were no false findings.

**Consequences.**
- On iOS the plan's acceptance is not measured yet.
