# 0155 G5 of a library, its settings and its registry forms

2026-12-13 · M17 · study §3.2, §3.3. Details taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

**Decision.**

- `deliver.library.settings` are merged into the pack's settings with `form: library`. The app's units never see them, so no app unit key moves. iOS: `libraryForm` (project, `spm` | `xcframework`, default `spm`), `coordinates` and `registry` (identity), `registryToken` (secret). Android: `coordinates` (`group:artifact`) and `registry` (identity), `pomLicense` and `pomScm` (project), `registryUser` and `signingKeyId` (person), `registryToken`, `signingKey`, `signingPassword` (secret). Secrets reach a command only through `env` (`pack/secret-in-argv` covers the library's adapter and checks).
- G5 of a library on a target: `record` requires the library's identity fields (not the app's), and `release/semver` and `release/surface` hold in place of the icon; `floors` are the registry's (`deliver.library.floors`); `local` runs `deliver.library.checks` (the registry answers, with its token in the environment); `package` runs the form's `package` (a source archive, a zipped XCFramework with its checksum, or a signed AAR with its POM); the packet gains `form: library` and `library` (coordinates, registry, the surface's size, what the consuming app must declare, privacy). The upload is out of scope, as for an app.
- Registry forms: iOS `spm` (default) and `xcframework`; Android `maven`. The library's version reaches its units only through the release units (`release.json`, `release.properties`), outside G3's hash.
- `target link <t> --set coordinates=… registry=…` sets the identity fields; `target secret <t> registryToken --prompt` records the token's reference.
