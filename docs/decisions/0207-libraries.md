# 0207: the libraries of the greenfield engine

**Status:** accepted by the owner, 2026-12-16 (M0 spikes, in commit `5776e0a` under `spikes/m0/`; removed after M1). Plan §3.6–§3.9.

## Decision

| Need | Choice | Licence | Why, from the spike |
|---|---|---|---|
| CEL: parse, type-check, evaluate | **`cel-core` 0.5** | MIT OR Apache-2.0 | Follows cel-go's architecture. Its checker accepts the engine's record types through the `ProtoTypeResolver`/`ProtoRegistry` traits: `loan.nope` is `UndefinedField`, `loan.title + 1` is `NoMatchingOverload`, both with spans; record values evaluate and construct. Maps are `BTreeMap`: iteration is deterministic. `size` counts code points; integer overflow is an error; `matches` uses the `regex` crate (no look-around, linear time). |
| YAML reading with positions | **`saphyr-parser` 0.4** | MIT OR Apache-2.0 | Event stream with start and end markers (line, column, character index) for every node. Duplicate keys, anchors and aliases, tags and multiple documents all arrive as visible events, so the engine refuses them as its own rules. 10 MB parse in 1.4 s unoptimised. The IDE already uses it. |
| JSON Schema generation | **`schemars` 1.2** | MIT | Draft 2020-12 from the Rust types; externally tagged enums become `oneOf` with `additionalProperties: false`. |
| JSON Schema validation | **`jsonschema` 0.66**, default features off | MIT | Errors carry keyword, instance pointer and schema pointer. |
| Canonical JSON | **`serde_jcs` 0.4** | MIT OR Apache-2.0 | Passes the RFC 8785 vectors and sorts keys by UTF-16 code units. **Refuses** an integer outside ±2⁵³ ("integer outside safe range"), where `serde_json_canonicalizer` silently rounds 9007199254740993 to …992. |
| Pack templates | **`minijinja` 3** | Apache-2.0 | Strict undefined reports the template, line and expression; generic filters (naming) are plain Rust functions; whitespace control through `SyntaxConfig`. |
| Signature verification | **`ssh-key` 0.7** (RustCrypto) | Apache-2.0 OR MIT | Verifies `ssh-keygen -Y sign` signatures in process, checks namespace and data. Signing stays with `ssh-keygen` (the key never leaves the machine). |
| Writer lock | **`std::fs::File::try_lock`** | — | Advisory lock; a second open is refused with `WouldBlock`; the kernel releases it when a holder is killed with SIGKILL. No crate, no PID probing. |
| Recorded operations | **`json-patch` 6** | MIT/Apache-2.0 | RFC 6902 diff and apply round-trip. |
| IDs | **`uuid` 1** with `v7` | Apache-2.0 OR MIT | Time-ordered. |

**Rejected:** `cel` 0.16 (maps are `HashMap`: one expression gave 6 different orders in 20 runs; no checker); `serde_json_canonicalizer` (silent rounding).

## Consequences and limits found

- **CEL profile:** `1 == 1.0` is true (heterogeneous equality), but `1 < 1.5` is a check error (no cross-type ordering). Written into `03-expressions.md` as a rule; the IR writer's prompt says so.
- **`cel-core` is young** (0.5, one maintainer, cel-go conformance claimed). If it stalls, the engine forks it; nothing outside `sherpa-expr` sees its types.
- **Schema errors on tagged enums are coarse:** a bad step reports `oneOf` at `/steps/0`. `sherpa-ir` refines it: when the instance has exactly one known tag key, it re-validates against that branch and reports the branch's errors.
- **Positions:** `saphyr-parser` gives character indexes; `sherpa-text` computes byte offsets and UTF-16 columns from a line table.
- `jsonschema` is used with default features off (no remote reference fetching).

## Amendment, 2026-12-16 (M1): time is `jiff`, and `chrono` is an exception inside `cel-core` only

- `cargo deny` reports **RUSTSEC-2026-0543: `chrono` is unmaintained** (all versions; alternatives `jiff`, `time`). The engine's own time type uses **`jiff` 1** (`sherpa-base::Timestamp`: RFC 3339 in, UTC out, shortest fractional seconds).
- `cel-core` depends on `chrono` (and `chrono-tz`) for CEL timestamps. When `sherpa-expr` adopts `cel-core`, the advisory is accepted **for that path only** in `deny.toml`, with this decision as the reason, and timestamps cross the boundary as RFC 3339 text. If a maintained `cel-core` release drops `chrono`, or the advisory gains a vulnerability, the engine forks `cel-core` and moves it to `jiff`.
