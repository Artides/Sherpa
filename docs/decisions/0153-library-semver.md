# 0153 A library's version: the least the IR's levels and the surface ask

2026-12-13 · M17 · study §3.2, §3.3.

> **Amended, by what the code does (2026-12-14, `docs/sherpa.md` Appendix A, item 20).** The version is positional, not `--version`: `sherpa release cut <app> <version>`; `release cut <app>` with no version shows the proposal and cuts nothing.

**Decision.**

- `release cut` of a composition delivered as a library on any target computes the least next version (`semverMinimum`, `src/core/library.ts`): the first release is at least `0.1.0`; after that, the highest of `levelBetween` over the IRs of the composition's closure since the last release, and the surface's own difference (an element gone or changed is major, a new one minor; an IR gone from the closure is major). A release recorded with no surface asks only a newer version.
- `release/semver` refuses a cut below it (exit 5), with the reasons. The release records what it published, `release.surface: {closure, elements}` (schema additive), for the next cut.
- One version covers both targets, which keeps them in parity. A library has no build number unless some target delivers the composition as an app.
- `release cut <composition>` with no `--version` shows the proposal (`releasePropose`) and cuts nothing. For an app it says the version is the owner's choice.
- G5's record layer checks the same rule (`release/semver`), and `release/surface` when the release recorded no surface, or the library changed after the cut (its closure or surface is not what the record says).
