# 0027 What M3 does without

2026-12-11 · proposed at M3

- **No emulator, no device.** Android tests run on the JVM. A Composable, the navigation host and the string resources are compiled; nothing runs them. That a view obeys the state holder's `visible` and `enabled` sets is checked by the verifier's checklist only, as on iOS.
- **No Gradle wrapper.** The generated project is run with the Gradle the configuration names. The sample names the copy a Gradle wrapper left under `~/.gradle` on the machine it was built on.
- **Versions are pinned in the pack.** Kotlin 2.0.21, AGP 8.9.1, Compose BOM 2024.12.01 and the rest are written in the pack's templates and repeated in its allowlist. A project that needs others edits its copy of the pack.
- **Build output beside the code.** Gradle writes `build/` and `.gradle/` inside `generated/android` and inside the module people own. They are ignored by git and left out of the hash an approval is bound to.
- **Parity is not checked.** Both targets pass the same vectors, each in its own test run. Nothing compares the two, and nothing compares the views. That is G4, at M4.
- **The composition of the sample was frozen again.** It named one target. It was made a draft, given both targets and frozen again as 0.1.0 with the recorded stand-in answers, replacing its frozen copy and its approval. The domain, the port and the feature were not touched.
- **Mutation testing covers feature IRs.** See decision 0026.
- **Types.** `timestamp`, `duration` and `bytes` have no Kotlin spelling in the pack yet, as on iOS.
