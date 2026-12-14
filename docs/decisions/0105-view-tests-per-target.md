# 0105 View tests by target: Android on, iOS off until a pack can read SwiftUI's tree

2026-12-13 · integration · amends 0100 and M14 question 3 (`docs/m14/study-m14.md` §3). The owner chose the option below.

> **Amended by 0140 q8 and 0148 (M16).** iOS view tests are to become hosted unit tests in a generated test host, turned on only after 0105's five seeded defects are measured there. Measured at integration (below, "Measure, iOS hosted"): 5 of 5 defects are found, but the clean screen is not clean, and the cause is in the views the models wrote, so iOS stays off. **Amended by 0109:** the pack generates the test host, and the view rules gained the three points. With the two screens rewritten by a model, the clean screen is clean and 5 of 5 defects are found (below, "Measure, iOS hosted, with the generated test host"). iOS view tests are on.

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

**Measure, iOS hosted (integration, after M16; on a copy).** The copy set `viewTests: true` and the simulator through `SHERPA_IOS_DESTINATION`; it was generated with no model call. The pack does not generate a test host yet (0145, Limits), so one was added by hand to the copy's `App/Notes.xcodeproj`: a unit-test bundle `NotesFeatureViewTests` with `TEST_HOST` and `BUNDLE_LOADER` set to `Notes.app`, a synchronized folder `App/TestHost/NotesFeatureViewTests/` with the generated `ViewTests.swift`, `vectors.json` and `views.json`, the `NotesFeature` and `NotesNoteStore` products, and a test action in the scheme. `xcodebuild test` ran the 12 scenarios (56 steps) in about 40 s, and the engine's `viewObservationProblems` compared the trees.

- **The template as it is** reads an empty tree at every step, hosted too (224 `view/missing`). Six changes to the template made the tree real, each needed:
  1. the window is made on the app's `UIWindowScene`;
  2. assistive technology's automation mode is turned on once per test class (`_AXSSetAutomationEnabled` from `libAccessibility.dylib`, a private API, in a test only; without it SwiftUI builds no elements, even in an app);
  3. the run loop is given 150 ms after the layout;
  4. the screen is put in a `NavigationStack`, as the app does, so its toolbar (`addNote`) is rendered;
  5. an element's identifier is read through `accessibilityIdentifier` on any object that answers it (SwiftUI's elements do not conform to `UIAccessibilityIdentification`), and only identifiers that are nodes of the IR are kept (UIKit names its bars `Notes`, `Toolbar`);
  6. a text field with no label is read by its placeholder, the title SwiftUI gives it; the resources come from the test bundle, not `Bundle.module`.
  These changes are not in the pack's template yet: they go in with the generated test host, and change 2 is a private API the owner should accept first.
- **The clean screen, as the model wrote it**, then gives 72 findings:
  - `view/missing` ×40 and `view/order` ×20: `.accessibilityIdentifier(noteRows)` on the `Section` of rows gives every row's buttons the identifier `noteRows`, so `openNote` and `archiveRow` are never seen. With `.accessibilityElement(children: .contain)` before it (tried by hand on the copy) the rows read as the IR says.
  - `view/hidden` ×8: with no notes, the empty `Section` has no element, and the IR shows `noteRows`. Android keeps the empty container.
  - `view/label` ×4: the multi-line body field (`axis: .vertical`) has no label and no placeholder once it has text; VoiceOver reads only the text. The view needs `.accessibilityLabel`.
- **The five defects**, seeded one at a time into `NoteListView.swift` with the `.contain` correction (its own 8 `view/hidden` and 4 `view/label` subtracted):

| Seeded defect | Found as |
|---|---|
| none (the screen with `.contain`) | `view/hidden` ×8, `view/label` ×4 (above) |
| add hidden when there are notes | `view/hidden` ×20 |
| archive label "Delete …" | `view/label` ×20 |
| retry without its identifier | `view/missing` ×2 |
| archive before open in the row | `view/order` ×20 |
| open always disabled | `view/enabled` ×20 |

That is 5 of 5, with the same counts as Android, so the comparator and the hosted reading work. iOS is not turned on, because the clean screen is not clean, and making it clean means rewriting model units (`screenView/NoteList` and `screenView/NoteEdit`), which a regeneration with no model call cannot do. **Next:**
- the pack's skill or rules for SwiftUI views gain the three points above (a container's identifier with `.contain`, a list container that exists when empty, a label on every text field);
- the pack generates the test host, with the six template changes;
- the two screens are regenerated with a model, and the measure is run again.

**Measure, iOS hosted, with the generated test host (0109; on a copy).** The test host and the template's six changes are now generated by the pack. The guide for `screenView` units has the three points, and a node with a text of its own is no container. `screenView/NoteList` and `screenView/NoteEdit` were rewritten by the implementer (claude-haiku-5-5). The defects were seeded one at a time into `NoteListView.swift`:

| Seeded defect | Found as |
|---|---|
| none (the clean screen) | nothing |
| add hidden when there are notes | `view/hidden` ×20 |
| archive label "Delete …" | `view/label` ×20 |
| retry without its identifier | `view/missing` ×2 |
| archive before open in the row | `view/order` ×20 |
| open always disabled | `view/enabled` ×20 |

That is 5 of 5, with no false finding and the same counts as Android, so the sample sets `viewTests: true`. A first model run had put `.contain` on the notices as well (`view/label` ×8 on the clean screen); 0109 has both runs and their cost.
