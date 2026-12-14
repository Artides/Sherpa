# 0023 What M2 does without

2026-12-10 · proposed at M2

- **One target.** The sample is configured for iOS only (`targets: [ios]`); Android returns with its pack at M3. The tests of the spec side still run on two targets with stub packs.
- **Composition.** No code is generated from a composition IR, and there is no app shell. The feature's flow view (`NotesFeatureFlowView`) is the root a host app shows. M4.
- **Motion.** A route that names a motion token is lowered to `withAnimation(MotionTokens.<token>)` around the push. Nothing checks the result on screen.
- **Fakes of several ports.** A fake records the calls of its own port; the order of calls across ports is not compared.
- **Translations.** The pack writes a `Localizable.strings` per language of the catalog and a `Strings` enum; plural rules are not handled.
- **Views are tested through the state holder.** `isVisible` and `isEnabled` are compared with the vectors; that the SwiftUI view obeys them is checked by the verifier's checklist only, not by a UI test.
- **Simulator.** Build and tests need Xcode and the simulator named in `adapters.ios.destination`.
