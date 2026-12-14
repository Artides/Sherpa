# 0024 A pack says how its code and its tools are read

2026-12-11 · proposed at M3

**Context.** After M2 the engine itself knew Swift: the pattern of a public declaration, of an import, of a compiler error, of an XCTest result, the `.swift` extension, the `.package(` of a manifest. A second target would have doubled each of them inside the core.

**Decision.** The pack declares them, in a `read` block of `pack.yaml`, as regular expressions with named groups:

- `sources`: which generated files are source (linted, and they must carry the header).
- `problems`: the lines of tool output that report a problem (`message`, and `file` and `line` when the tool gives them).
- `test` and `passed`: the line that reports one test (`name`, `result`).
- `public`: a declaration other files can use (`kind`, `name`). It is how the engine holds a model to the stub.
- `import`: an import (`module`), checked against `architecture.yaml` by prefix: allowing `kotlinx.coroutines` allows `kotlinx.coroutines.flow`.
- `moduleImport`: how the code of another IR is imported, from the names of that IR (`{Module}`, `{package}`).
- `dependency` and `dependencyFiles`: a dependency in a build file, checked against the pack's allowlist.

The core has no word of Swift or Kotlin left in it. Templates and paths get the names of an IR in every spelling a target needs: `Module` (`NotesNoteStore`), `slug` (`notes-note-store`), `package` (`notes.notestore`), `packagePath`.

**Rejected.** A parser per language in the core: exact, and a new dependency and a new failure mode for each target. A plug-in written in code beside the pack: a pack would stop being data that a person can review.

**Consequence.** The patterns are approximations. `public` on a line that is not a declaration, or a declaration spread in a way the pattern does not expect, is misread. The Kotlin pack compiles in explicit API mode so that everything visible says `public`.
