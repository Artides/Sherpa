# 0109 iOS view tests run hosted in a generated test host; the SwiftUI view rules; the private API stays in the test host

2026-12-13 · stream `s/ios-views` · carries out 0140 q8 and 0148 (M16); amends 0105 and 0145 (Limits).

**Context.** 0105 measured hosted view tests on iOS with a test host added by hand: the tree is real once six template changes are made, 5 of 5 defects are found, and the clean screen is not, because of three things the models wrote. It left three steps: the pack generates the test host, the pack's view rules gain three points, and the two screens are regenerated with a model and measured again.

**Decision.**

- **The test host.** When the project turns view tests on for iOS (`viewTests: true` or a list with `ios`), the iOS pack writes each feature's view tests to `App/TestHost/<Module>ViewTests/` (`ViewTests.swift`, `views.json`, `vectors.json`), not to the package's tests. The app project gets one hosted unit-test bundle per feature of the composition, `<Module>ViewTests`, with `TEST_HOST` and `BUNDLE_LOADER` set to the app, a synchronized folder of its own, the feature and its ports linked, and a test action in the scheme. With view tests off, the project, the scheme and the package are the same bytes as before.
  - The pack says so with `viewTests: {host: app, hostOnly: [...]}`; units carry `hosted: true`, so the package lists no hosted file among its tests; `deliver.app.hostIds` names the objects of a test host. Additive schema changes only.
  - G3 of a feature runs `deliver.app.adapter.viewTests` (`xcodebuild test` of the app's scheme, `-only-testing:<Module>ViewTests`) on the app of the first frozen composition that holds the feature, and compares its `SHERPA-VIEW` lines as before. With no such app, or a host that printed nothing and failed, the finding is `view/host`. With neutral hooks, `viewTestsHooks` runs the hosted tests a second time with the bodies.
- **The template** has 0105's six changes: the window on the app's `UIWindowScene`; automation mode on once per test class; 150 ms of run loop after the layout; the screen in a `NavigationStack`; the identifier read through `accessibilityIdentifier` on any object, keeping only nodes of the IR; a text field with no label read by its placeholder; the data read from the test bundle.
- **The SwiftUI view rules** are a guide for `screenView` units only (`skills/screenView.md`): a container's identifier comes after `.accessibilityElement(children: .contain)`; a list container exists when it is empty (a `VStack` that always takes room, as an empty `Section` has no element); every text field has `.accessibilityLabel`. The engine gives a model unit the guide `skills/<kind>.md` of its kind when the pack has one, and the guide is part of the unit's inputs. So only the two screens of the sample needed a model, not every iOS unit.
  - Each form was first tried by hand on a copy with the generated test host. `Section` with `.contain` still leaves `view/hidden` ×8; the `VStack` with `minHeight: 1` clears it; the two labels clear `view/label` ×4. On that hand-fixed screen the clean run gave nothing and the five defects were found with the counts below.
  - The first model run put `.contain` on the notices too, which have a text and an action, and each notice was then read as "" (`view/label` ×8). The rule now says a node with a text of its own is no container: its identifier goes on its text, and its actions follow as siblings.
- **The private API.** `_AXSSetAutomationEnabled` from `libAccessibility.dylib` is called only in the generated test host: never in the app target, its sources or a release build. **Taken by the integrator on the owner's standing instruction, approved by the owner on 2026-12-13 (0160).** It is checked:
  - the pack names what only the test host may contain (`viewTests.hostOnly`);
  - G4 layer 5 (`project`) fails with `project/private-api` when a unit that is not hosted, or a source of a module people own that the app links, names one, and when the release product holds one: the pack's `declared` command scans every file of the archived `.app` and prints `SHERPA-DECLARED {"kind": "private-api", …}`;
  - tests: the symbol is in no unit but the hosted view test; the app target's only synchronized folder is its own; the scheme's build action has no test bundle; G4 fails on the product and on an owned source; the script finds the name in a product.
  - Measured on a copy: the unsigned release archive of the app has no `private-api` line, and the debug test build, whose `PlugIns/` holds the test bundle, has both.

**Measure (on a copy, after M16).** The copy set `viewTests: true`, the simulator through `SHERPA_IOS_DESTINATION` and a throwaway signer (`approvers simulate`). The implementer (claude-haiku-5-5) rewrote `screenView/NoteList` and `screenView/NoteEdit` from the guide. Then `xcodebuild test` ran the app's generated test host (12 scenarios, 56 steps), and the engine's `viewObservationProblems` compared the trees. The five defects were seeded one at a time into `NoteListView.swift`.

| Seeded defect | First model run (guide without the notice rule) | Second model run (guide as committed) |
|---|---|---|
| none (the clean screen) | `view/label` ×8 (the four notices with `.contain`) | nothing |
| add hidden when there are notes | `view/hidden` ×20 | `view/hidden` ×20 |
| archive label "Delete …" | `view/label` ×20 | `view/label` ×20 |
| retry without its identifier | `view/missing` ×2 | `view/missing` ×2 |
| archive before open in the row | `view/order` ×20 | `view/order` ×20 |
| open always disabled | `view/enabled` ×20 | `view/enabled` ×20 |

The first run's column leaves out the clean screen's 8 findings, which every seeded run also had. The second run finds 5 of 5 against a target of at least 4, with no false finding and Android's counts (0105).
- **How the model ran.** A real run in a copy needs an accepted G0 baseline for the prompts, cases, schemas and packs as they are now, and the sample's baseline predates them, so `sherpa generate` refused (`g0-blocked`). The full G0 suite ran on the copy three times, at $3.04, $2.59 and $2.42. Each time it failed on cases that read the committed sample: `notes-repair-seeded` saw the two stale screens rewritten as well; once the sample had the new screens, `notes-verify-skill-seeded` no longer found the text it edits, and `notes-scenario-blind` missed one run. So nothing was accepted. The screens were written by G0's own `notes-generate` case, kept with `--keep` ($0.06 the first time, $0.17 the second), and put into the copy with their lock entries. With no model call, `sherpa generate` then found every unit current.
- **Cost:** about $8.28 in all, of which $0.23 for the two writings of the screens.

**Consequences.**
- The sample sets `viewTests: true`. Its iOS plan gains the test host (`App/TestHost/NotesFeatureViewTests/`), the test bundle in `Notes.xcodeproj` and the test action in the scheme. The two screens are the second run's, and every other iOS unit is the same bytes under a new header. `drift --root examples/notes` is clean.
- G0's case `notes-verify-skill-seeded` edits the new `NoteListView.swift` (the retry's identifier, after its `.disabled`). The sample's G0 baseline and its iOS G3 approvals no longer match: the owner accepts a new baseline and approves again, as after any regeneration.
- 0145's limit (the test host is not generated) is lifted.

**Limits.**
- The iOS pack stays 0.3.0: its templates changed, and the input hashes in the headers say so. M17 edits the packs' `deliver.library` in parallel; this change touches only the view tests, the test host and the view rules.
- One app hosts a feature's view tests: the first frozen composition, by ID, that delivers an app with it. A feature in no app has `view/host` at G3 while iOS view tests are on.
- The scan of the product looks for the names as bytes; an API reached by a name built at run time would not be seen. The rule is in the guide and in G4 only for what the pack lists.
