# 0152 The surface is hidden at the packaging boundary, and checked at G3

2026-12-13 · M17 · study §3.2, §3.3, §10. Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

**Decision.**

- No template of a module changes its access modifiers for library delivery. Lowering access in the shared templates (Swift `package`, a Kotlin `@RequiresOptIn` marker) would change the key of every unit of the app sample, which the stop rule forbids (study §10). It is a correction to the study (§3.2).
- The surface is hidden where the library is packaged:
  - iOS: the library's `Package.swift` has every module as a target and one product, `{Library}`, whose module re-exports the surface's modules and the modules people own (`@_exported import`). Features are targets no product names.
  - Android: the library's build depends on the surface's modules with `api`; features come in only through the composition's own dependencies.
- G3 of a library composition runs `buildLibrary`, then compares the top-level public declarations of what the library exposes with the surface's declarations (`read.public`, unindented lines only): the units of the surface's IRs (not tests), the library's own units, and the sources of the modules people own. `library/extra-public`: a public declaration the surface does not name; `library/missing-public`: a declaration the surface names that nothing makes public. A module people own keeps its implementation types internal and its factory public; the fixture's native modules do (`test/fixtures/library/native/`).
- `deliver.library.dependencies` names what the consumer app's units may depend on beyond the allowlist: the library itself, staged (`../library/{Library}`, `sherpa.stage:{slug}-library`).
- The implementer guide `skills/library.md` is not written: with no access lowering it has nothing to say, and no model writes a library unit.

**Measured (0158).** A consumer can still import a feature module on iOS and use a feature's public type on Android: the boundary is the surface's contract, not a compile error. The choice between accepting that and lowering access in library delivery only is the owner's (0158).
