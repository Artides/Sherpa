# 0204: the Rust engine's IR editor and operation log

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R2, OD-30, SR-1). Crates `sherpa-yaml` (`edit`), `sherpa-ir` (`operations`,
`link_write`, `refs`).

## Decision

A recorded `set` operation is applied by the Rust engine's own editor, `sherpa_yaml::edit`, not by a port of eemeli/yaml's
`Document`. The editor works on the text: it parses it (the parser of 0198), finds the node a path leads to by its range,
and writes again only the pair or the item the edit changes, with the engine's emitter (`write`). Everything else stays
byte for byte: comments, blank lines, quoting, flow collections, key order.

- **Paths and errors are eemeli's.** `set_in` makes the collections a path needs that are not there (a map for a key, a list
  for an index, holes as `null`); a path through a scalar fails with eemeli's "Expected YAML collection at …. Remaining
  path: …", which the engine shows as "the path does not lead into a map or a list" (`engineMessage`). `delete_in` of a
  missing key does nothing.
- **What an edit writes.** A scalar goes on the key's line; a map or a list goes below it, two spaces deeper; a new key goes
  after the map's last pair at its indentation; a new item after the list's last item. In a flow collection the value is
  written in flow style. A collection left empty is written `{}` or `[]`. A comment on the line of a key whose value is
  replaced stays on that line.
- **The bytes are not eemeli's (OD-30).** So a chain of operations the TypeScript engine recorded does not replay in Rust:
  its `to` hashes are of eemeli's text. The sample has no operation log; fixtures that have one are written again by the
  Rust engine.
- **The operation log** (`operations.ts`) is ported as it is: `record` (no step for an operation that changes no byte; a
  last line that was recorded and never written is dropped, S1-00), `apply_and_record`, `replay` from the frozen copy the
  chain starts at, `hand_edited`, `drafts`. Lines are written with JavaScript's `JSON.stringify`.
- **On it:** `ir link` (`link-write.ts`: interface snapshots, asset hashes), `ir replay`, and the rename the engine makes
  for a refactor (`renameElement`, with its trial on a copy). `ir refs` and `ir graph` read only.

## Evidence

- `cargo xtask probe yaml.document --n 10000`: every IR file of the sample, its frozen copies and the fixtures, edited by
  random `set` and `delete` paths (existing paths, new keys, items past the end, paths through scalars, values of every
  kind, strings that need quoting or several lines): the candidate's text reads as the same data as the oracle's, keeps
  every comment the oracle kept, and fails with the same error. 12 files × 10,000 (seed 2): 119,996 of 120,000 the same.
  The 4 others are one case, a whole document replaced by a string that starts with spaces: the oracle's library writes
  it as `|1` with the lines indented two spaces, which it reads back with one space fewer. The Rust text reads back as
  the value given. An IR is never such a document.
- `crates/sherpa-ir/tests/operations.rs`: chains of random operations recorded by the Rust engine, from a frozen copy or
  from a written file, on every IR file; each replays to its own `to` hashes, and every text the editor writes parses with
  no error.

## Consequences

- A person's IR file changed by the Rust engine differs from what the TypeScript engine would have written only where the
  edit is; the rest of the file is as it was. The TypeScript engine rewrote the whole document (its `toString`).
- The settings edit (`settings.ts:338-340`) uses the same editor when it is ported.
