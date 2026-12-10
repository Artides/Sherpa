# 0020 Unit keys, the lock file and the cache

2026-12-10 · decided at M2

- The key of a unit is the hash of its inputs. For a template unit: the template and its data. For a model unit: its slice of the IR as written in the file, the interface snapshots it sees, the stub template, the pack version, the path, the model ID, the implementer prompt, the pack's guide and code rules, and the team's code-side rules.
- `generated/<target>/sherpa.lock.json` is committed. Per file it records the unit, the IR and version, the writer, the key, the hash of the content and, for a model unit, the model that wrote it. A file is `current` only if its content has the hash of the lock and the lock has the key of the plan. Anything else is `missing`, `stub`, `stale` or `edited`, and G3 refuses all four.
- `.sherpa/cache/units/<key>.json` (not committed) keeps what a model wrote for a key once it passed its checks. The same key gives the same bytes with no model call; with the lock and the files in git, a fresh clone needs no model either.
- A file enters the lock and the cache only after the checks of its IR pass. Failed work stays on disk for the person who takes over and is `edited` to the engine.
- The header of a file names the IR version. When a new version leaves a unit's key unchanged, the engine rewrites the header line and nothing else.
- Minimal-diff mode: when a model unit is stale, the implementer gets the previous file and is told to change only what the IR change requires. After the checks pass, the engine compares the regions between `// sherpa:<id>` marks and reports each region that changed although its element did not. The report is advice for the reviewer; it does not fail the run.
