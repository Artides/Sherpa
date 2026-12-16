# 0200: The store, the lock, the clock and the CLI skeleton in Rust

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R1). Crates `sherpa-store`, `sherpa-cli`.

## Decision

- **Writes and logs** keep S1-04's and S1-00's promises: a file is written to a temporary file beside it and renamed over
  it; a log line torn by a crash is cut before the next append and never read; folders are listed in JavaScript's order.
- **The lock** is the TypeScript engine's `.sherpa/.lock`, same record, same texts: made with `O_EXCL`, re-entrant in a
  process, taken over when its process is gone on this host or when it cannot be read, and released only by its holder.
  Taking it finishes a swap left part way (S1-02) and takes away one left before its journal. Whether a process is there
  is asked with `kill -0`; the host is `gethostname`. No `unsafe` code (the workspace forbids it).
- **The clock** reads `--now` and `SHERPA_NOW` as ECMAScript's date-time format, with V8's leniency on days (`02-30` runs into
  March) and its local time for a date-time with no zone. V8's legacy forms (`Dec 15 2026`, `2026-1-5`, a space for `T`, an
  offset with no colon, an unsigned six-digit year) are refused: `--now` is a test facility, and its help names ISO.
- **The CLI skeleton**: the usage text is the TypeScript engine's, taken from `ts-oracle-2`; the argument grammar (the
  switches, every other flag taking the next word); usage errors on stderr with exit 2; the refusals of `--now`,
  `SHERPA_TOOLS` and `SHERPA_SEED` (exit 5, JSON with `--json`); a held lock (exit 4, its holder with `--json`). A command
  the TypeScript engine answers and this engine does not yet says so with exit 2.

## Evidence

Corpus C0 (`cargo xtask diff --corpus C0`): 22 cases, every one the same as the oracle (output, exit, the project's files
after). `cargo test -p sherpa-store`: the writes, the torn line, the order of files, the lock and its takeover, swaps, and
34 date texts read as Node reads them.
