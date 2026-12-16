# 0208: glob matching is `globset`

**Status:** taken in M4 (slice c2), 2026-12-16, under the owner's standing instruction to choose maintained crates over ports (plan §3.6). Recorded for review.

## Decision

The engine matches the globs packs declare (`ignore` and a delivery form's `ignore`, FS-PACK-40; the `files` and `scan` steps of recipes, FS-PACK-31) with **`globset` 0.4** (MIT OR Unlicense, part of the ripgrep project).

## Why

- Packs name tools' own files by glob (`**/xcuserdata/**`, `.gradle/**`); the engine must not hard-code any platform folder (FS-PRIN-17), so it needs glob matching.
- `globset` compiles many globs into one matcher, is maintained with ripgrep, has no unsafe surface the engine reaches, and its syntax (`*`, `**`, `?`, `[...]`, `{a,b}`) is the common one pack authors know.
- Paths are matched as `/`-separated text relative to the target's root, so a match does not depend on the machine.

## Limits

- A glob that does not compile is a pack error (`pack/glob`) when the pack loads; the engine does not guess.
- `literal_separator` is on: `*` does not cross `/`; `**` does.
