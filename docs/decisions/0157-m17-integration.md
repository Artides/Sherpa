# 0157 What M17 leaves for the integrator: CLI, RPC, README, G0

2026-12-13 · M17 · `docs/parallel.md`. The files below belong to the M15 stream, so M17 changed none of them.

> **Amended, by what the code does (2026-12-14, `docs/sherpa.md` Appendix A, items 20 and 21).** `release cut` takes the version as a positional argument (`release cut <app> <version>`), not `--version`. The packs' bump to 0.4.0 has not happened: both are still 0.3.0, left to the owner.

**CLI (`src/cli/main.ts`).**

- `sherpa release cut <composition>` with no `--version`: print `api.releasePropose(root, composition)` (the least version, its level and reasons; for an app, that the version is the owner's) and cut nothing. With `--version`, `release/semver` refusals exit 5 (`refused`), and the answer carries `semver`.
- `sherpa delivery show [composition]`: `api.deliveryShow(root, app?)`, each target's form and its source.
- `sherpa library surface <composition> --target <t>`: `api.librarySurfaceOf(root, app, target)`, what `api.json` holds.
- `target link ios --set coordinates=… registry=…` and `target secret <t> registryToken --prompt` need no change: they are settings of the pack.

**RPC (`src/server/rpc.ts`).** `release.propose`, `delivery.show`, `library.surface`, mapping the functions above. `status` already carries `delivery` and, with one composition, `targets.<t>.delivery`.

**README.** Rows: "Deliver a library" (the interview's delivery question, or `delivery: {ios: library}` in the config; `generated/<t>/Library|library` and `INTEGRATION.md`); `release cut` without `--version`; G4's `consumer` layer; the G5 library variant.

**Packs.** One bump of both packs to 0.4.0 with one regeneration of the sample, together with the view-test stream's change (0156).

**G0.** The interviewer and brief-writer prompts, the brief, config and pack schemas, and the case `notes-interview-vague` (label `delivery`, floor 1) changed: one full re-acceptance with real models, about $1.5–3, and $0.3–0.6 for the case's label.
