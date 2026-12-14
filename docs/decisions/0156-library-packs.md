# 0156 The packs' library form, and one version bump at integration

2026-12-13 · M17 · study §8 step 5. Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

> **Not yet done (2026-12-14, `docs/sherpa.md` Appendix A, item 21).** The bump to 0.4.0 below has not happened: both packs are still 0.3.0. It is left to the owner (one bump and one regeneration of the sample).

**Decision.**

- Each pack adds one block, `deliver.library` (schema additive: `data: api | integration`, `when: deliversLibrary | hasPrivacy`), and its own templates (`templates/library/`) and scripts (`scripts/library.mjs`, `scripts/check-registry.mjs`). Nothing else of the packs changes, so the stream that edits `packs/ios` for view tests merges cleanly.
- iOS units: `Library/api.json`, `Library/Package.swift`, `Library/Sources/{Library}/{Library}.swift` (the entry) with the privacy manifest beside it, `Library/INTEGRATION.md`, `Library/Sherpa-InfoPlist.xcconfig`, `Library/release.json`, and the consumer app (`Consumer/`: a package `ConsumerKit` with the override and its contract test, and an Xcode app project that links it and includes the xcconfig fragment).
- Android units: `library/` (a Gradle build of its own including the generated build and each module people own, `build.gradle.kts` with `maven-publish` and signing, the manifest with the derived permissions, `consumer-rules.pro`, the entry, `INTEGRATION.md`, `release.properties`) and `consumer/` (an app that resolves the library from `{work}/m2` only).
- With a library delivered, the app's units are not written for that target: `generated/ios/App` and `generated/android/app` do not exist.
- **The packs' version stays 0.3.0 in this branch.** A bump changes the header of every generated file and so the sample; the view-test stream changes `packs/ios` too. One bump to 0.4.0 at integration, covering both streams, with one regeneration of the sample, is cheaper and merges cleanly. The integrator does it.
