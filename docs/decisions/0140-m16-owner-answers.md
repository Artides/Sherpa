# 0140 M16: the owner's answers to the study's questions

2026-12-13 · M16 (`docs/m16/study-m16.md` §8) · the owner accepted the recommended option of every question. The study is the source of the design; this file records only what was chosen. The stream's own decisions take 0141–0149 as they are written.

1. **0041 is superseded: the engine writes the app.** It does so on every target whose pack has `deliver.app`. People keep their modules in `native/<target>/`, each with one factory, and the bodies of their hooks. There is no app-level folder of people's code.
   - **The library is deferred to M17** (`docs/m17/study-m17.md`). The owner first made library delivery a first-class choice, then narrowed M16 to the app: "the MVP should just allow the app implementation", with the door left open. The library design is unchanged and moves to M17: the choice in the interview and the brief, a public surface, a semver, registry forms, a consumer check at G4, and G5's library variant.
   - **What M16 does to keep the door open** (study §3.9):
     1. The pack capability is `deliver`, with the form `app` and the shared tables at the `deliver` level.
     2. One engine seam, `deliveryOf`, returns `app`.
     3. The config has no `delivery` key yet; `app` is implied, and adding the key later is additive.
     4. The brief has no `delivery` section, and the interviewer does not ask; adding them later is additive.
     5. The release record's `targets.<t>` is an open map validated against the packs' settings, and the build number is required only when the form declares it.
     6. G4's layer 5 is named by the form (`project` for an app), and G5's layers have generic names (`floors`, not `store`).
     7. The app's entry is a function, `make{App}(environment)`.
     8. `appFacts` stays neutral.
   - **Question 11, answered for M17:** a library may not leave a port to the consuming app. Every port ships its module behind the generated `make{App}(environment, overrides)`. The consumer may override a port and check it with the contract test kit.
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
