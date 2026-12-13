# 0140 M16: the owner's answers to the study's questions

2026-12-13 · M16 (`docs/m16/study-m16.md` §8) · the owner accepted the recommended option of every question. The study is the source of the design; this file records only what was chosen. The stream's own decisions take 0141–0149 as they are written.

1. **0041 is superseded: the engine writes the app.** It does so on every target whose pack has `project`, by default. People keep their modules in `native/<target>/`, each with one factory, and the bodies of their hooks. There is no app-level folder of people's code.
   - **Extended by the owner the same day:** library delivery is a first-class choice, not an opt-out.
     - The interview asks, for each target, whether to deliver an app or a library. The brief records the answer, and G1 approves it.
     - `delivery: app | library` in the config takes its default from the brief. A value that differs from the brief is `delivery/mismatch`.
     - A library has a declared public surface, a semver derived from the IR's version levels, and a pack-declared registry form.
     - It is checked at G4 by a generated consumer app, and released through G5's library variant (study §3.9–§3.10).
     - A library may not leave a port to the consuming app (question 11): every port ships its module behind the generated `make{App}(environment, overrides)`. The consumer may override a port and check it with the contract test kit.
2. **Identity and version live in one owner-signed release record per app, outside the IR.** `release` units carry the values into the project's bytes, outside the G3 hash, so a team change or a new release reopens no G3.
3. **Only an owner signs a version of the record,** for every change.
4. **The release check is split.**
   - G4 gains a reproducible fifth layer, `project`: an unsigned release build, whose declarations are compared with what the IR derives.
   - A new G5 holds everything that depends on a machine, a secret or the date, and ends with an owner's approval.
5. **Online store checks are advisory,** run only with `--online`. `release: {online: required}` in the config makes them blocking at G5.
6. **Secrets on a person's machine** are keychain items with an empty trusted-app list, so every read asks the person. CI uses `env:` references. Sherpa stores no secret, only references.
7. **The Xcode project comes from a pack template.**
   - It uses the JSON format if the pinned Xcode builds and archives it; otherwise the property-list format with synchronized folders.
   - The first measurement decides between the two.
   - XcodeGen, pinned through the pack's `tools`, is the fallback.
8. **iOS view tests become hosted unit tests in a generated test host** (this amends 0105). They are measured on 0105's five seeded defects before iOS is turned on.
9. **The M10 pilot's real run waits for M16.** One G0 re-acceptance serves both.
10. **A new capability or data use in a version, or a changed purpose text, is a P6 exception** that a person signs.

Also decided on the same day: the owner removed the spending cap on model runs. Cost is tuned once the product is final; every run still reports what it cost.
