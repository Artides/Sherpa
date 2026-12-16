# 0209: the recipe parsers and recorded files

**Status:** taken in M4 (slice d), 2026-12-16, under the owner's standing instruction to choose maintained crates over ports (plan §3.6). Recorded for review.

## Decision

| Need | Choice | Licence | Why |
|---|---|---|---|
| `parse: plist` (FS-PACK-31): XML and binary property lists | **`plist` 1** | MIT | Reads both formats into a typed value; dates and data are distinct variants, so the engine maps them to RFC 3339 and base64 itself. Widely used, maintained. |
| `parse: xml` (FS-PACK-31) | **`roxmltree` 0.21** | MIT OR Apache-2.0 | Read-only tree with document order, attributes with namespaces resolved; no network, no DTD expansion (refuses entities), so a manifest cannot make the engine fetch anything. |
| Recorded files' bytes in a tool recording (FS-PACK-37) | **`base64` 0.23** (the version `plist` uses, so the lock holds one) | MIT OR Apache-2.0 | A recording is JSON lines; a product's property list may be binary. Standard alphabet, padded. |

## Consequences

- Attribute names of `parse: xml` keep their prefix as written (`android:versionName`), because packs name them that way; the namespace URI is not shown.
- A binary property list's `data` becomes a base64 string and a date an RFC 3339 UTC string with `Z`, as FS-PACK-31 says.
- A tool recording's outcome may hold `files`: paths written with `{root}`, `{work}` or `{cache}` first, each with its bytes in base64. The recipe runner writes them before the step's capture reads them. A recorder of real runs does not yet collect files a program wrote; recordings that need them are written for the test (the shadow run of M4 records outputs only).
