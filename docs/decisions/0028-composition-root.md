# 0028 A composition becomes a root and end-to-end tests

2026-12-11 · proposed at M4 · the developer chose "composition root + end-to-end tests" over a runnable iOS app

**Context.** G4 asks for an integrated build through the composition IR and for end-to-end scenarios. Until M4 nothing was generated from a composition.

**Decision.** A pack may have units of kind `composition`. Both packs of the engine write, with programs alone:

- **A root.** `<Module>Root` takes the wired ports as arguments and makes the flow of each feature; `<Module>RootView` shows the entry feature. Who makes the ports, and when, is the host's business.
- **End-to-end tests.** For each feature of the composition (`from: composition.feature`), the feature's own frozen vectors are replayed through the root, not through the feature's flow. The vectors are copied byte for byte beside the tests.
- **A module.** The composition is one more module of the generated tree, depending on every IR in its closure (`closureOf`).

A composition waits (`waitingOf`) while a file in its closure has no frozen copy at the version it requires: it is planned and reported, and nothing is written for it.

**Limits.** One entry feature, app scope only, no navigation across features: the planner refuses the rest by name. The end-to-end tests script the ports from the vectors, so they prove the wiring and the flow, not the module people wrote; that module has its contract tests (G3). No runnable app is generated: an Xcode project is not something a template writes reliably, and the Android host activity is left to people as well.
