# 0144 Each module people own exports one factory; the generated app makes every module through it

2026-12-13 · M16 · study §3.4, §3.9 item 7. Supersedes 0041's "the constructor of every module"; amends 0102 ("the host passes the default").

**Decision.**

- Each port gets a generated `{Port}Environment` in its own module (iOS `Sources/{Module}/{Port}Environment.swift`: `files: URL`, `request: @Sendable (String) async -> Bool`; Android `{Port}Environment.kt`: `files: File`, `request: suspend (String) -> Boolean`, `platform: Any?` for a `Context`). It sits in the port's module, not the workspace, so adding it reopens only the port's G3, never every IR's.
- The module people own exports `make{Port}(environment:)` (Swift) or `make{Port}(environment)` (Kotlin, in the package named after the module's folder). `read.factory` is the pack's pattern; G3 of a port on a target that delivers an app refuses a module without it (`port/provider`).
- The app entry is a generated function, `make{App}(environment)`, with `SherpaEnvironment` and a public initializer, called from a thin platform `main` (`@main struct … App`, `MainActivity`). An optional port with no module gets its `Default{Port}()`. The Android entry asks for a capability's permissions with the Activity Result API; the iOS entry leaves the asking to the module that calls the framework.
- Decided by the stream on 0140 q1's delegation: the Kotlin factory lives in the package named after the module folder (`notestore.makeNoteStore`), since the generated entry must import it by name.

**Engine decisions not in 0140.** Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160). The Kotlin factory's package (above), and the factory's one argument, a `{Port}Environment` the engine generates from `SherpaEnvironment`, so a module never sees the platform's context type it does not ask for.
