# 0149 Migrating to M16: packs 0.3.0, the hosts deleted, one factory per module

2026-12-13 · M16 · study §3.9, §9; owner's answers 0140 (q1, q9).

**Decision.**

- Both packs go to 0.3.0: `deliver`, `deliver.app`, `settings`, `environments`, `tools`, `release.checks` and the unit `environment`. Every generated file of a project made with 0.2 changes its header line only; the lock's content hashes, which leave the header out, do not change, so no G3 reopens for that.
- Each module people own adds one file with its factory (`make{Port}(environment)`, 0144). The sample's two are written by people: `native/ios/NoteStore/Sources/NoteStore/Factory.swift` and `native/android/notestore/src/main/kotlin/notestore/Factory.kt`.
- A composition that names `app.targets` gets its app project on the next `sherpa generate`. The project's machine values move from `adapters.<target>` in the config to `sherpa target link <target> … --per-project` or the environment (`SHERPA_IOS_DESTINATION`, `SHERPA_ANDROID_GRADLE`, `SHERPA_ANDROID_SDK`); `sherpa tools ensure` replaces `sherpa tools gradle`.
- **Deleted**, as 0041 is superseded (0140 q1): `examples/notes/app/` and `examples/steps/app/`, the host apps people wrote; and `src/core/generate/gradle.ts`, whose download of Gradle is now the general `tools` of a pack (its test moved to `test/tools.test.ts`). The README's host instructions are to be replaced with `sherpa generate` and the app's build commands.
- The steps pilot's port fixture declares `motion` and `background.after-restart` with their purposes, which replace the hosts' usage text and permissions (0083). When the pilot is written again, the IR writer is to ask for capabilities and data, and D-004 of the steps log, which put the permissions in the hosts, is to be superseded.
