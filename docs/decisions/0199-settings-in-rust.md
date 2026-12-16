# 0199: Settings in the Rust engine, before the workspace is ported

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R1). Crate `sherpa-settings`.

## Decision

Pack-declared settings (0141) are resolved in Rust as `src/core/settings.ts` resolves them, in the same order and with the
same texts: the variables of the process (an identity value only with `SHERPA_IDENTITY_OVERRIDE=1`, a project value only with
`--allow-env`), the project's file in the person's settings folder, `machine.yaml`, the committed source of the field's
scope (`.sherpa/config.yaml` `settings`, then the deprecated `adapters`; the person's `settings.yaml`), then the pack's
`from`, its tool, its default. Paths are joined and normalized as Node joins them; a project's file is named by the hash of
its root folder; a secret is a reference and is never read here.

Three parts wait for later slices, and refuse rather than answer differently:

- **An identity value from a release record**: the record's chain and signatures come with the workspace (R2) and the
  release module (R5). A project with a `.sherpa/release` folder gets "not ported yet (0199)" for an identity field.
- **The schema checks** of `.sherpa/config.yaml` and `pack.yaml` (R2's validator): until then a file is read as its data.
  A config the schema refuses is ignored by the TypeScript engine; the property suite writes only valid ones.
- **Reading a secret's value** (`reveal`, the keychain through `security`): with the subprocess layer and the commands
  that need it.

## Evidence

`cargo xtask probe settings.resolve --n 300 --seed 9`: 300 generated worlds (variables of the process, a person's settings
folder with `machine.yaml`, project files and `settings.yaml`, a home folder with or without the Android SDK, three projects
with random `settings` and `adapters` in their config), every field of both packs of every project: 29,700 answers, all the
oracle's (values, sources, problems).
