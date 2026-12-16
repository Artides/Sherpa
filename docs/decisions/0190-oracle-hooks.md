# 0190: Hooks that make the TypeScript engine an oracle for the Rust port

**Status:** accepted, 2026-12-16 (S7-R0-01…R0-04, R0-11; OD-29). The engine at the tag `ts-oracle` is the reference the Rust engine is proven against (plan §5.4). These hooks let a test see, from outside a process, everything that engine does.

## Decision

- **The call capture (R0-01).** `SHERPA_CALL_LOG=<file>`: every call the model runner builds, cached or not, with or without a recording, is appended as one canonical-JSON line: `label`, `role`, `model`, `effort`, `maxTokens`, `system`, `messages`, `tools`, `output`. Run logs keep only the prompt's hash; this line is the prompt itself, so two engines can prove they send the same prompts. It stays after the cutover, as a debugging facility.
- **Tool recordings (R0-02).** `SHERPA_TOOLS=<file>`: every program the engine would run through `realExec` (Xcode, Gradle, a pack's script) is answered from a YAML file of answers (`program`, `args` exactly or `argsMatch`, optional `cwd`, `exit`, `output`, `files` to write). Answers are taken in order: the first unused match, then the last match again. A program with no answer gets exit 127 and a message; nothing real runs. Accepted only with `SHERPA_RECORDING` and never on the engine's own sample, as `--now` (0174); refused with exit 5.
- **The exec log.** `SHERPA_EXEC_LOG=<file>`: every program the engine runs, scripted or real, is one canonical-JSON line (`program`, `args`, `cwd` relative to the root, `env` delta, `timeoutMs`).
- **Portable paths.** In the tools file and the exec log the project's root is written `{root}` and the Node running the engine `{node}`, so that answers recorded in one copy answer in another and two engines' logs compare.
- **The served-answer export (R0-03).** `SHERPA_RECORD_SERVED=<folder>`: the scripted provider appends every answer it served to `<folder>/recording.yaml`, and the tests' tool stand-ins every answer they served to `<folder>/tools.yaml`, including answers a test computes in a callback. A test's run can then be replayed by a spawned engine of either language. A test device, deleted at the cutover.
- **Seeded randomness (R0-04).** `SHERPA_SEED=<n>`, on the terms of `--now`: every random value the engine draws comes from **SplitMix64** seeded with `n` (state += 0x9E3779B97F4A7C15; z = (z ^ z>>30)·0xBF58476D1CE4E5B9; z = (z ^ z>>27)·0x94D049BB133111EB; z ^ z>>31, all on unsigned 64 bits). Today that is the name of every temporary folder (`<prefix>` + 6 characters, each `0-9a-z`[next mod 36], drawn again if it exists). The WebSocket token is not drawn from it: a test gives `--token`. Record IDs are still `CH-n`/`D-nnn` at `ts-oracle`; S6-08's GUIDs, written in Rust, draw from the same generator under a seed. Reference values: seed 1234567 gives 6457827717110365317, 3203168211198807973, 9817491932198370423.
- **The engine's own path (R0-11).** `{sherpa}` is the command line of the running engine: in TypeScript `[execPath, …execArgv, argv[1]]`, in Rust `current_exe()`. A pack command's argument that is exactly `{sherpa}` is spliced into its arguments (the packs use it from S5-08, `{sherpa} pack-tool`); `hook install` writes it, each word quoted, after preferring a `sherpa` on `PATH`. Hooks written before keep working until Node is removed; the R9 docs say to run `sherpa hook install` again.

## Why

A port that builds one prompt differently, or runs a build with one argument more, would pass every test that answers by label. These hooks make the prompt and the argv observable, and let a spawned engine reach G3, G4 and G5 with no platform tool (IDE follow-up F-10).

## Proof

`test/model.test.ts` (the call log is the exact calls, nothing when off); `test/oracle-hooks.test.ts` (G3 on a feature and G4 on the composition run in-process, their served answers exported, and a spawned `sherpa gate run` on a fresh copy gives the same layers, the same trace and parity reports, and logs every program it ran; the refusals without a recording and on the sample).
