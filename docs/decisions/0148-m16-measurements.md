# 0148 What M16 measured, and what each measure decided

2026-12-13 · M16 · study §3.9 item 7, §9 step 2; owner's answers 0140 (q7, q8). Every measure ran on a copy of the sample, with the pinned tools of the packs and the simulator and emulator named only in the copy.

**Decision.**

- **The Xcode project is a property list** (0140 q7, 0145). A hand-written project in the property-list format with one synchronized folder (objectVersion 77) builds for the simulator in about 28 s and archives unsigned with Xcode 27.2. `xcodebuild -convert-project` writes the JSON form (`project.xcproj`); 27.2 builds it, but Xcode 26.6 cannot open it ("missing its project.pbxproj"), and the pack pins 27.1, where the JSON form is opt-in. So the pack writes the property list; the JSON form is a later pack version once the pinned Xcode makes it the default.
- **The generated iOS app** (14 units under `generated/ios/App/`) builds, archives with `Info.plist`, both `.lproj` folders and `PrivacyInfo.xcprivacy` in the product, and runs on the simulator showing the Notes list. `declared.mjs` reads from the archive: name Notes, id `local.sherpa.notesapp`, version 0.0.0, build 0 (the placeholder of an app with no record), a privacy manifest, the placeholder icon.
- **The generated Android app** (12 units under `generated/android/app/`), a separate Gradle build with AGP 8.9.1 and `compileSdk`/`targetSdk` 36, runs `assembleDebug` and `bundleRelease` with R8. Its merged manifest has `targetSdk` 36 and one permission, the implicit `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` that AndroidX adds (the pack's `app.implicit`). It runs on the emulator and shows "Notes / No notes yet / New note".
- **ktlint decides the shape of the Kotlin entry**: expression bodies, one argument per line in a call that does not fit. The first form failed the pack's lint and the generation tried a repair, which the empty recording refused; the template was fixed, and no model was called.
- **The sample regenerates with no model call** on both targets (`SHERPA_RECORDING` with `answers: []`): every other generated file changed only its header (`pack@0.3.0`).

**Not measured.**

- iOS hosted view tests on 0105's five seeded defects (0140 q8). Measured later, at integration (0105, "Measure, iOS hosted"): 5 of 5 found, but the clean screen is not clean because of the views the models wrote, so iOS view tests stay off.
- 0105's Android rerun: the feature modules are unchanged at `compileSdk` 35; `targetSdk` 36 applies only to the app build.
- The package scripts with real keys (signatures are a final follow-up), and the online checks, which have no pack command yet.
