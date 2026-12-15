# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Sherpa is a **headless engine** (TypeScript, Node ≥ 22, ESM, MIT) for spec-driven development of native mobile apps: a developer interview becomes a versioned YAML **IR**, and the IR becomes SwiftUI and Jetpack Compose code, through gates G0–G5 that are programs. `docs/sherpa.md` (Italian) is the full description of the engine as it is; `README.md` lists every CLI command. Where a document and `src/` disagree, the code is right.

## Commands

```sh
npm install
npm run typecheck                       # tsc --noEmit
npm test                                # vitest run (all of test/**/*.test.ts)
npx vitest run test/flow.test.ts        # one file
npx vitest run test/flow.test.ts -t "a name"   # one test by name
npm run build                           # tsc → dist/ (dist/cli/main.js is the `sherpa` bin)
npm run sherpa -- <command> --root examples/notes   # the CLI from source (tsx src/cli/main.ts)
```

What CI runs (`.github/workflows/ci.yml`), all with no model and no platform tool:

```sh
npm run typecheck && npm test
npm run sherpa -- ir check  --root examples/notes
npm run sherpa -- drift     --root examples/notes
npm run sherpa -- ir replay --root examples/notes
npx tsx scripts/replay.ts --root examples/notes     # D1 replay, run on a clean second clone in CI
```

Generated documents, each guarded by a test that fails when stale:
- `docs/protocol.md` sections ← tables in `src/server/rpc.ts`: `npx tsx scripts/protocol.ts` (`test/protocol.test.ts`).
- `docs/ir-reference.md` ← `schemas/ir/*.schema.json`: `npx tsx scripts/schema-reference.ts` (`test/docs.test.ts`).

## Tests never call a real model

- Tests answer for models with recorded/scripted answers (`test/support/stand-in.ts`, `ScriptedProvider`) and for Xcode/Gradle with stand-in tools. Any CLI command can run model-free with `SHERPA_RECORDING=<file>` (the sample's is `examples/notes/fixtures/recording.yaml`).
- Many tests copy the sample and drive whole flows: each test file gets a temp folder (`test/support/temp.ts`), timeout 60 s. Helpers for a frozen sample, signers and flows are in `test/support/` (`code-side.ts`, `signers.ts`, `flow.ts`).
- Signed work happens only on **copies** of the sample with `approvers simulate` (a throwaway `simulated-owner`). Never sign, simulate or commit approvals in `examples/notes` itself; the sample has no real approvers file (see `docs/followups.md`).
- The real provider is `claude-code` (headless `claude -p`, the subscription). Do not start anything that calls a real model without the owner's go-ahead.

## Architecture

**One library, two fronts.** `src/core/api.ts` is the use-case surface. `src/cli/main.ts` (the `sherpa` command) and `src/server/rpc.ts` (JSON-RPC, `sherpa serve`, transports in `serve.ts`) both call it. Every method in `rpc.ts` is a table entry: `doc`, `cli`, `params`, flags (`reads`, `long`, `signs`, `base`, deprecated `change.*` aliases) and `run`. `rpc.describe` and `docs/protocol.md` are generated from that table, so a new or changed method means: edit the table, then regenerate the protocol doc.

**The pipeline.** interview → brief (G1) → IR files (G2, freeze) → generated code per target (G3) → G4 on the composition → G5 release. G0 is the eval suite that gates changes to prompts, packs, schemas and models. Main areas of `src/core/`:
- `spec/`: the interview and the brief. `ir/`: checks, linker, recorded operations, versions. `cel/` and `interpreter/`: the reference interpreter that computes scenario vectors and walks.
- `gates/`, `packets/`, `policy.ts`: gates (layers run in order, stop at the first that does not pass), packets a person signs, the policy (shadow only).
- `generate/`: plan, unit keys, lock, drift, the repair loop. Everything platform-specific lives in **packs** (`packs/ios`, `packs/android`): the engine holds no Swift or Kotlin.
- `model/`: providers and roles. `eval/`: G0.
- `flow/flow.ts`, `change/`, `backport/`: the two flows (A spec→code, B code→spec→code) over one session record `.sherpa/changes/CH-n.yaml`. `flow.status` and `flow.next` decide step order; `waiting` says which person act is due.
- `hand/`: code people write that stays (seed/unit rungs). `signing.ts`, `approvers.ts`: SSH signatures (`ssh-keygen -Y sign`) and the approvers chain.
- `workspace.ts`, `store.ts`: loading a project and the map of `.sherpa/`. `ide.ts`, `projections/`: data shaped for clients.

**Invariants that span many files:**
- **Only the engine writes the IR.** Every draft change is an operation recorded in `.sherpa/ir/operations/<file>.jsonl`. A draft that is not the end of its chain fails G2 with `ir/hand-edited`. Frozen files never change: a change goes through `ir bump`.
- **`generated/<target>/` is never edited by hand.** Each file is in `sherpa.lock.json` with the hash of its inputs, the header line excluded from hashes. A hand edit is drift. Code people own lives in `native/<target>/`.
- **Determinism:** unchanged inputs mean zero model calls and zero diff (`sherpa replay`). Stored oracles (`vectors.json`, `walks.json`) are written at freeze and only read afterwards.
- **No default is taken for a person.** Questions wait; approvals are bound to the hash of the packet shown. Keys stay on the server's machine (a `key` is always a path). Machine values and secrets never go in the repository: they live in `~/.config/sherpa/` or are references.
- **Exit codes**, the same for the CLI and RPC `data.exit`: 0 ok, 1 failed, 2 usage, 3 waits for a person, 4 paused (resumable), 5 refused.

**The sample** `examples/notes/` (notes app, 4 IR files, iOS and Android) is committed **frozen with its generated code**, and CI checks that it has no drift and replays cleanly. Do not regenerate or modify it casually.

## Project conventions

- Code, comments, docs and commit messages are in English. `docs/sherpa.md` is the exception: it is in Italian.
- Architectural decisions are numbered files in `docs/decisions/NNNN-<slug>.md` (currently up to 0189), cited by number in code comments and commits (e.g. "0165: …"). Milestone reports are in `docs/m<N>/`. Follow-ups left open on purpose are in `docs/followups.md`.
