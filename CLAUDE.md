# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Sherpa is a **headless engine** for spec-driven development of native mobile apps: a developer interview becomes a versioned YAML **IR**, and the IR becomes SwiftUI and Jetpack Compose code, through gates G0–G5 that are programs. It is being **rewritten from scratch in idiomatic Rust** on branch `sherpa/rewrite` (decision 0206). The plan is `docs/rewrite/plan.md`; the functional specification, the only source of behaviour, grows in `docs/rewrite/spec/`; milestone reports go in `docs/rewrite/reports/`.

The old TypeScript engine and the abandoned port are history: tags `ts-oracle-2` and `legacy-final`. Documents with a "before the rewrite" banner (`docs/sherpa.md`, `README.md`, `docs/protocol.md`, …) describe that old engine and are inputs to the specification, not truth about this code. Design inputs (old schemas, packs, prompts, profiles, G0 cases) are in `docs/rewrite/inputs/`.

## Commands

```sh
cargo xtask ci              # everything CI runs: fmt, clippy -D warnings, tests, deny, layering
cargo test -p <crate>       # one crate
cargo run -p sherpa-cli -- --version
```

## Rules of the rewrite (non-negotiable, owner 2026-12-16)

- **No TypeScript idiom adapted or derived.** Idiomatic Rust only: typed models, `thiserror` errors per crate (`anyhow` only in binaries and `xtask`), no `unwrap`/`expect` in library code, ownership without `Rc<RefCell>`, async only at the edges (model providers, tools, server).
- **No code from the old crates or the TypeScript engine.** TypeScript may be read (`git show ts-oracle-2:<path>`) only to learn *what* the old engine did where the documents are silent; record it in the spec as "observed behaviour". Never copy structure, names or texts as design.
- **Standards and maintained crates** over ports: CEL per cel-spec, `jsonschema`, RFC 8785 canonical JSON, a maintained YAML parser.
- **Every spec rule has an ID** (`FS-<area>-<nn>`) and at least one test annotated `// spec: FS-…`.
- Crate layering points downward only (plan §3.1); `cargo xtask ci` refuses an upward edge.

## Tests never call a real model

Model answers come from scripted or recorded providers; Xcode and Gradle from tool recordings. Do not start anything that calls a real model without the owner's go-ahead. The one real run is at M11, after the owner's go-ahead.

## Invariants (kept from the old engine, plan §0 decision 6)

Only the engine writes the IR; `generated/<target>/` is never edited by hand; determinism (unchanged inputs mean zero model calls and zero diff); no default is taken for a person; one green light per flow; reads write nothing; every step resumes after a crash; one writer at a time; secrets and machine values never in the repository; packs hold all platform knowledge; exit codes 0 ok, 1 failed, 2 usage, 3 waits for a person, 4 paused, 5 refused.

## Project conventions

- Code, comments, docs and commit messages in English. `docs/sherpa.md` is in Italian and is rewritten at M11.
- Decisions are numbered files in `docs/decisions/NNNN-<slug>.md` (the rewrite starts at 0206), cited by number in code and commits. Commit messages end with "IDE impact: none" or a queued need.
- Never push, never merge into or commit to `develop` or `main`, never force-push.
- `ide/` (the old IDE) is untouched until the IDE rewrite.
