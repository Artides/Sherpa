# 0010: Code intelligence: sourcekit-lsp for Swift, highlight-only for Kotlin

**Status:** accepted, 2026-12-14 (S2, built in I8). For the reviewer: Kotlin is left out on the state of its server
today, not on a measurement (refinement Q-8).

## Context

Plan 8.2 asks S2 to choose between adopting a language server for both languages, for one, or none ("highlight-only with
Open in Xcode / Android Studio"). Servers are found on the machine, never bundled. S2's measurements are in
`docs/ide/reports/S2.md`.

## Decision

1. **Swift: `sourcekit-lsp`**, found with `xcrun --find sourcekit-lsp`, then on the `PATH`. Kotlin: no server. A Kotlin
   file is highlighted only, with **Open in Android Studio**.
2. **One server per Swift package.** The package of a file is the nearest folder holding a `Package.swift`, going up from
   the file and staying inside the project's root. The server starts when the code view first opens a Swift file of that
   package, and stays up until the window closes (it is killed with the window: no process outlives the IDE).
3. **Configured for the iOS simulator, through `initialize`.** `initializationOptions.swiftPM`: `triple`
   `<arch>-apple-ios<N>.0-simulator` (the Mac's architecture; `N` from the package's `.iOS(.vN)`, 17 when it says none),
   the simulator SDK (`xcrun --sdk iphonesimulator --show-sdk-path`) given to the Swift compiler (`-sdk`), the C compiler
   (`-isysroot`) and the linker (`-syslibroot`), and `scratchPath` in the IDE's data folder
   (`<data>/lsp/<hash of the package's path>`). Nothing is written into the project. Without all three SDK flags the
   server's diagnostics are false or missing (S2).
4. **What the IDE asks for:** completion (in an editor that accepts typing), hover, go to definition and diagnostics. The
   whole text is sent on each change (files here are small). Diagnostics are pulled after a pause in typing and taken
   when pushed. A definition inside the project opens that file in the code view, on its line; one outside (the SDK's
   interfaces) is named in a notice instead.
5. **Degrades to highlight-only with one line saying why**, never a dialog:
   - the engine runs on another machine (the files the server needs are not here);
   - no `sourcekit-lsp` on the machine, or no iOS simulator SDK (Xcode not installed or not selected);
   - the file is in no Swift package (the Xcode app's own files): the server still answers about the file alone, and the
     line says that it is partial;
   - the server stopped: it is started again once; after a second stop in the same window it stays off, and the line
     says so;
   - Kotlin: "No Kotlin language server is used (decision 0010)", with Open in Android Studio.
6. **The client holds no toolkit.** `ide-editor::lsp` (framing, requests, server requests, discovery, configuration,
   lifecycle, state line) is tested without a window against the real server on a copy of the sample, and against a
   scripted stand-in for crashes. The window only adapts it to the editor's completion, hover, definition and
   diagnostics hooks.

## Consequences

- A cold first completion takes 9–13 s on this machine (the server builds the package's modules first); the line says
  "Indexing" meanwhile. Warm: about 3 s. Memory peaks above 1 GB during that build (the server's compiler processes) and
  settles near 70 MB.
- The Xcode project's files get partial answers only, until a build server is in scope.
- Adding Kotlin later is one more discovery and configuration entry; the client and the window part do not change.
