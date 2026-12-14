# 0122 Versions of artifacts, stale writes refused, and the workspace event

2026-12-13 · M15 · study §1.5, question 4.

**Decision.**

- **Version.** `sha256:` of the file that holds an artifact: an IR's YAML (also for `<IR>@<target>`), a brief, a change's record (`src/core/ide.ts`, `artifactVersion`). `workspace.state`, `ir.read`, `file.read` and the `workspace` event give versions.
- **`base`.** A write whose table entry has `base` takes an optional `base`. When the call's turn comes in the queue, the server compares it with the live version. When they differ, the call gets `-32001` with `data: {artifact, base, live}` (exit 5), and nothing runs. There are no locks and no leases: a crashed IDE holds nothing.
- **`workspace` event.** After each write, the server compares the stamps (mtime and size) of every file under `.sherpa/` except `cache/` and `runs/`. It sends the changed paths with their versions and `by`: the call's ID. At the periodic check, and before a write starts, a change no call made is sent with `by: "outside"`.

**What was checked.** Two clients read the same draft; B renames on its version; A's rename on the old version is refused with B's version as `live`, and the file is unchanged; A was told B's write with the new version; A's rename with the live version goes through. A file edited outside the server is told at the next tick as `outside`.

**Limits.** Generated code is not watched: it is large, and the IDE reads it from the disk or with `file.read`. A stamp compares the time of the last write and the size, not the bytes.
