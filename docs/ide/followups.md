# Sherpa IDE: follow-ups for the engine

What the IDE needs from the engine and does not have, one entry per gap (format: `docs/ide/plan.md` section 11). The IDE
does not change the engine: each entry says how the IDE degrades until the owner changes it, and what the IDE changes once
it has.

Status of each entry: **verified** means it was checked against `src/` (file and line given); **to verify** means it is a
candidate of the plan not yet checked against the code.

## Protocol and behaviour

### F-01: No `flow` event
- Kind: missing event. Found in: I0 (plan 11.1), verified: `EVENTS` in `src/server/rpc.ts:575-583` has `stage`, `progress`, `finding`, `approval`, `waiting`, `workspace`, `inbox`, `release`, `log`.
- Needs: to know a flow's status changed without asking.
- Does today: reads `flow.status` of every shown flow after each `stage` (finished, failed, cancelled), `waiting` and `workspace` event (plan 3.5).
- Proposed: an event `flow {id, phase, step, waiting}` after any call that changes a record.
- Re-alignment: the flow driver in `ide-core` drops the re-reads; its tests assert one read fewer per step.

### F-02: The text of a staged packet is not kept
- Kind: missing field. Found in: I0 (plan 11.1b), verified in `docs/ide-guide.md` §4 and `flow.resultPacket` (`src/server/rpc.ts:320`, `long: true`, a write).
- Needs: to show again, after a restart or in a second window, the exact text whose hash `waiting.packet` names.
- Does today: re-stages with `flow.resultPacket {fate, reason}` from `change.asked` (a long write that waits in the write queue), or `gate.packet` for the brief, and enables Sign only if the hash matches.
- Proposed: keep the packet's text beside its hash in the record, and a read `flow.packetText {id}`.
- Re-alignment: the packet card reads it at once; the re-stage path stays only for records made before.

### F-03: `ir.rename` has no dry run and no choice of derived names
- Kind: missing parameter. Found in: I0 (plan 11.2), verified: `ir.rename` takes only `{id, element, to}` (`src/server/rpc.ts:373-381`).
- Does today: the preview is built from `ir.refs` before the call; derived names are not offered.
- Proposed: `dryRun: boolean` returning `{files, changed, prose, linked}` without writing, and `derived: string[]` to choose.
- Re-alignment: the rename dialog shows the engine's preview, not the IDE's guess.

### F-04: The engine's bytes of an edited generated file are not served
- Kind: missing method. Found in: I0 (plan 11.5), verified: the lock holds only hashes; `drift.restore` rebuilds model-written files only from the local cache (`src/core/generate/drift.ts:125-151`).
- Does today: the IDE snapshots a file when the person unlocks it (plan 7.6), in its own data folder.
- Proposed: `file.engine {path}` → the bytes the engine wrote, when it can give them, or why not.
- Re-alignment: the diff base comes from the engine; snapshots go.

### F-05: Generated code is not in `workspace` events, and `workspace` events come from polling
- Kind: missing event / behaviour. Found in: I0 (plan 11.6), verified: `stampsOf` walks `.sherpa/` only, skipping the unwatched folders (`src/core/ide.ts:73-89`); changes no call made are found by a periodic check every `--watch` seconds, 30 by default (`src/cli/main.ts:628`).
- Does today: the IDE watches `generated/` and `native/` itself with file-system notifications and calls `drift.check`, debounced (plan 3.14); it starts `serve` with a short `--watch` so outside changes to `.sherpa/` reach it.
- Proposed: file-system notifications in the server, and `generated/`, `native/` in `workspace` events.
- Re-alignment: the IDE's own watcher goes.

### F-06: The reserved `change` parameter
- Kind: missing parameter. Found in: I0 (plan 11.7), verified: `RESERVED` in `src/server/rpc.ts:556-565`.
- Does today: a second `sherpa serve --root <worktree>` and a second connection per worktree flow (plan 3.13).
- Re-alignment: one connection; the second-server code path is removed.

### F-07: `policy.show` is a write
- Kind: behaviour. Found in: I0 (plan 11.11), verified: no `reads: true` on `policy.show` (`src/server/rpc.ts:198`), so it waits in the write queue.
- Does today: shown as queued when a write runs.
- Proposed: `reads: true`.

### F-08: `drift.restore` restores a whole target, and only where the cache holds the bytes
- Kind: behaviour / missing parameter. Found in: I0, verified: `drift.restore` takes only `target` (`src/server/rpc.ts:480`); `restoreDrift` writes back every restorable drifted file of the target and leaves model-written files in `left` when the local cache no longer holds them (`src/core/generate/drift.ts:125-151`).
- Needs: "Discard my edit" for the files of one edit (plan 7.6, I5's negative test "Discard restores the engine's bytes").
- Does today: the confirm lists every file `drift.check` reports as drifted on the target, not only the edit's; files in `left` are shown with the engine's message. On a fresh clone (no cache) a model-written file cannot be restored by the engine.
- Proposed: `drift.restore {target, paths?}`, and F-04 so the engine can restore without its cache.
- Re-alignment: Discard sends the edit's paths; I5's negative test then holds on a clean clone.

### F-09: `flow.start` signs as a whole
- Kind: behaviour. Found in: I0, verified: `flow.start` has `signs: true` (`src/server/rpc.ts:202-206`), so over a connection that is not local every start is refused with `-32004`, also flow B and flow A from a request, which sign nothing at start (only `intent` with a key does).
- Does today: over WebSocket from another machine no flow can be started; the IDE uses standard streams, where it is local.
- Proposed: refuse only when the start would sign (an intent with a key).

### F-10: The engine cannot run its stand-in tools when started as a process
- Kind: missing behaviour (test support). Found in: I0 (owner's answer A, 2026-12-14), verified: a spawned `sherpa serve` uses the real tools (`session.exec` is set only in-process, `src/core/api.ts:133`) and replays models only from a static recording (`SHERPA_RECORDING`, `src/core/api.ts:121-123`); the sample's recording covers the interview, `ir.write`, G1, G2 and G3's risk review, not flow B (`examples/notes/fixtures/recording.yaml`); the engine's own flow B test answers `g2.probe` computed on the copy (`test/ide-client.test.ts`).
- Needs: drive flows A and B to `done` against a real `sherpa serve` with no model, no Xcode and no Gradle (plan, I1, I3, I5 acceptance).
- Does today (owner's choice A): flows to `done` are proven against recorded sessions and `FakeEngine`; the live suite covers what a spawned server can do with the sample's recording and no tool (handshake, reads, IR edits, gates that need no tool, the first steps of flow A).
- Proposed: an environment variable (e.g. `SHERPA_TOOLS=stand-in`) that makes `serve` use the stand-ins of `test/support/`, and recordings for flow B on the sample, made once by the owner.
- Re-alignment: the recorded sessions become a cache of the live suite; the proving scenarios run live on every platform where the engine runs.

### F-11: The engine says no version a client can tell apart
- Kind: missing field. Found in: I0, verified: `rpc.hello`'s `engine.version` is `package.json`'s `version`, `0.0.0` (`src/cli/main.ts:144`, `package.json`). A stale `dist/` answered I0's harness with a usage text from M0 (`dist/cli/main.js` of 2026-12-10).
- Does today: discovery refuses a `dist/` older than the repository's `src/` and runs the sources instead (`ide/crates/sherpa-client/src/discover.rs`).
- Proposed: a real version, or the commit, in `engine.version`, and `sherpa --version`.

## Documents

### F-D1: `ir.edit` on a frozen IR
- Verified: `rpc.ts` and `docs/protocol.md` say "a frozen IR gets a new version first"; `api.irEdit` refuses it ("open a new version first", `src/core/api.ts:240`). The IDE follows the code: no edit on a frozen file, `ir.bump` first.

### F-D2: The `diff` parameter of `flow.start`
- Verified: `rpc.describe` says only "code: the diff, as text" (`src/server/rpc.ts:213`); that the edit must already be on disk and that paths are relative to the target's root is only in `docs/sherpa.md` §6.4 and `docs/ide-guide.md` §3 (plan 11.12).

### F-D3: The states of generated code
- Verified: `UnitState` (`src/core/generate/write.ts:131`) has `current`, `revalidate`, `stale`, `stub`, `missing`, `edited`, `person`, `needs-revalidation`, `in-change`, and drift adds `unknown`. Plan 7.8 lists five. The IDE shows every state the engine gives, with the engine's message.

### F-D4: Template-written units and flow B
- Verified: the token rung reads the person's edit back from units the pack writes from templates (`src/core/change/token.ts`), and nothing in `src/core/backport/` or `src/core/change/` refuses an edit of a template unit; only `hand.adopt`/`hand.declare` refuse them (`adoptable`, `src/core/hand/hand.ts:37`). The plan's 7.6 rule "template units not editable" would block I5's token route; the IDE allows the edit for a code flow and lets the engine answer (decision 0003).

## Still to verify (plan 11, candidates)

- 11.3: no structure projection of an IR (outline, storyboard parse YAML): to verify in I4/I7.
- 11.4: no project place for storyboard positions: by design of the plan (IDE data folder); to write in I7.
- 11.8: real keys and a solo mode: open in `docs/followups.md`.
- 11.9: the stalled spec flow (Appendix A, suspect 1); `park` equal to `close` is verified (`flow.decide`'s doc, `src/server/rpc.ts:317`).
- 11.10: whether the engine runs on Linux and Windows: macOS verified in I0; Linux and Windows are not run for now (decision 0005), and wait for a manual run of the workflow with `platforms = all`.
- 11.13: the engine's package is private: verified (`docs/sherpa.md` §9.1); an IDE user must clone the repository.
