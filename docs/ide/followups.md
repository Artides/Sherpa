# Sherpa IDE: follow-ups for the engine

What the IDE needs from the engine and does not have, one entry per gap (format: `docs/ide/plan.md` section 11). The IDE
does not change the engine: each entry says how the IDE degrades until the owner changes it, and what the IDE changes once
it has.

Status of each entry: **verified** means it was checked against `src/` (file and line given); **to verify** means it is a
candidate of the plan not yet checked against the code.

## By what blocks people most (I9)

The entries keep their numbers; this is the order to take them in. "Person" is someone using the IDE on a real project;
"tests" means only the IDE's proofs are held back.

| # | Entry | What a person meets today |
| --- | --- | --- |
| 1 | F-26 No installable engine | The packaged app is useless without a clone of the engine's repository and a build |
| 2 | F-14 Flow A from an intent stalls on a frozen IR | A typed intent can end in a stall banner, with no act that moves on |
| 3 | F-25 Engine start and first reads take 2–3 s | A first open misses the 3 s budget (plan 8.1) by up to 0.4 s; the engine idles at 10–14 % CPU |
| 4 | F-08 `drift.restore` restores a whole target | Discard puts back every edited file of the target, not only the edit; on a fresh clone the IDE's own copy is used |
| 5 | F-04 The engine's bytes of an edited file are not served | The diff base exists only if the file was unlocked in the IDE |
| 6 | F-22 `hand.list` has no cap and no cap decisions | The cap shown is the default 2, and a cap accepted before shows as exceeded again |
| 7 | F-20 `generate.plan` does not mark tests | Editing a test file is warned, not refused |
| 8 | F-02 The text of a staged packet is not kept | After a restart the packet is staged again, a long write, before Sign is offered |
| 9 | F-09 `flow.start` signs as a whole | No flow can start over a connection from another machine |
| 10 | F-05 Polling for outside changes | Changes from a terminal arrive after up to 2 s; the polling costs CPU (F-25) |
| 11 | F-01 No `flow` event | None visible; more reads per step |
| 12 | F-15 `base` does not cover the transcript | Another window's answer shows as "the flow moved", not as a conflict |
| 13 | F-03 `ir.rename` has no dry run | The rename preview is the IDE's estimate from `ir.refs` |
| 14 | F-21 No provenance of a generated file | The inspector cannot link a file to its IR element |
| 15 | F-17, F-23, F-18 No structure, storyboard or graph projection | The IDE reads the IR's YAML; a new IR shape can break the outline and the canvas |
| 16 | F-16 `ir.read` serves only the working file | Older frozen versions are read from the engine's folder layout |
| 17 | F-24 No project place for storyboard positions | Moved positions stay on one machine |
| 18 | F-19 `ir.edit` rewrites values in its own style | A value edited in the side panel may come back reformatted |
| 19 | F-06 The reserved `change` parameter | A worktree flow needs a second engine and window |
| 20 | F-07 `policy.show` is a write | It waits behind a running write |
| 21 | F-11 No engine version | The IDE cannot tell a stale engine from a current one, except by file dates |
| 22 | F-12 `npx tsx` leaves the server running | None: the IDE runs the sources in one process |
| 23 | F-10, F-13 Test support | Nothing for a person; flows to `done` are proven only on scripts (decision 0004) |
| 24 | F-D1–F-D5 Documents | None |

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
- I9: measured on the packaged app with the sample open and idle, the engine (`serve --watch 2`, the IDE's default) uses
  10–14 % of one core and about 190 MB; the IDE itself 0.05 % and about 100 MB (`docs/ide/reports/I9/budget.json`). The
  polling is the probable cause; not isolated.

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
- I5 (decision 0008): where the engine leaves a file in `left`, the IDE puts back the engine's bytes it kept when the person
  unlocked the file, named as such in the confirm; verified live on a copy with no cache (`ide-core/tests/code_live.rs`).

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

### F-12: `npx tsx` leaves the server running when the IDE stops it
- Kind: document / behaviour. Found in: I1, verified: `tsx`'s CLI (`node_modules/tsx/dist/cli.mjs`, tsx 4.23) runs the script in a child Node process; stopping the process the IDE started (SIGKILL, or `kill_on_drop`) left the `serve` child running with the pipes open, and its calls kept being answered (I1's kill test, 2026-12-14: 11 orphaned servers found and stopped). `docs/ide-guide.md` §3 and `docs/sherpa.md` suggest `npx tsx <repo>/src/cli/main.ts serve`.
- Does today: discovery runs the sources as one process, `node --import <repo>/node_modules/tsx/dist/loader.mjs <repo>/src/cli/main.ts serve`, and on Unix starts the engine in a process group of its own and stops the whole group.
- Proposed: the guide names the one-process form; or the engine's own launcher script.

### F-13: No way to make a recorded call last, for tests of long calls
- Kind: missing behaviour (test support). Found in: I1, verified: `ScriptedAnswer` (`src/core/model/scripted.ts`) has no delay, and `unavailable` retries with a wait of 0 (`ProviderUnavailable(…, 0)`, `src/core/model/runner.ts:233`). A recorded G1 lasts milliseconds, so the live tests of cancel, kill and "reads while a write runs" depend on sending in one burst (cancel right behind the call; a queue of 30 calls before a kill).
- Does today: those tests send in bursts and were stable over repeated runs on macOS; a slower machine could in principle finish a call before its cancel arrives.
- Proposed: `delayMs` in a recorded answer, or an environment variable that slows every recorded call.
- Re-alignment: the tests wait for a `progress` event, then act.

### F-14: Flow A from an intent asks to revise a frozen IR when no scenario was kept
- Kind: behaviour. Found in: I3, verified live on a sample copy with the recording (2026-12-14): `flow.start {mode: spec, ir: notes.feature, intent}`, then `flow.next` runs `scenarios`; the recorded scenario writer proposes the sample's own scenarios, all refused as already there, so nothing is added and no draft is made; the status then says `next: revise` (`src/core/flow/flow.ts:195`, `c.status === "behavior"` with no check that a draft exists), and every `flow.next` fails with "CH-1 has no draft of notes.feature to revise: notes.feature is frozen" (`src/core/api.ts:1065`), exit 1, with `waiting` null. Flow B has the guard (`src/core/flow/flow.ts:159-160`: a frozen IR goes to `check`).
- Does today: the IDE shows the stall banner after two identical failures (plan 5.3) with the engine's message, and offers nothing that would loop (`ide-core/tests/flows_live.rs`, `a_typed_intent_on_the_frozen_feature_stalls_when_the_scenario_writer_adds_nothing`).
- Proposed: when the scenario step keeps nothing, `waiting` says so (an `unblock` with `why`: no scenario discriminates the intent; restate it or close the flow), instead of a machine step that cannot run.

### F-15: `base` on `flow.*` covers the record, not the interview's transcript
- Kind: behaviour. Found in: I3, verified live (2026-12-14): the `base` of every `flow.*` write is the version of `.sherpa/changes/CH-n.yaml` (`artifactFile`, `src/core/ide.ts:29`); in the interview, `flow.answer` appends to the transcript and leaves that file unchanged (`src/core/flow/flow.ts:385-390`). An answer sent by another window or the terminal therefore does not make the IDE's `base` stale: the IDE's own answer is refused because the flow no longer waits for an answer ("does not wait for an answer", exit 1), not with `-32001`. Nothing is answered twice, since the IDE always names the question (`T-n`) and the engine checks it.
- Does today: the IDE treats a person's act that fails while the flow has moved as "moved" (reads again, keeps the person's text, says it was not sent); a `-32001` is shown the same way (`ide-core/src/acts.rs`, `Acts::person`).
- Proposed: the version of a flow covers what its status is read from (record and transcript), or `flow.status` returns the version a write must name.

### F-16: `ir.read` serves only the working file
- Kind: missing parameter. Found in: I4, IR view (version switcher), verified: `ir.read` takes `{id, view}` only
  (`src/server/rpc.ts`, `ir.read`); `irRead` reads `ws.file(id)`, the working file (`src/core/api.ts:1153`). The frozen copies
  are at `.sherpa/ir/frozen/<id>/<version>.yaml` (`src/core/store.ts:36`).
- Needs: the text of an older frozen version, for the version switcher (plan 7.5).
- Does today (the owner's choice, 2026-12-14): reads the copy with `file.read` at that path, read-only
  (`ide-core/src/ir.rs`, `frozen_copy_path`). This relies on the engine's folder layout; it never writes.
- Proposed: `ir.read {id, version?}`, with `fileVersion` of the copy.
- Re-alignment: `Acts::ir_show` calls `ir.read` with the version; `frozen_copy_path` goes.

### F-17: No structure projection of an IR
- Kind: missing method. Found in: I4, IR view (outline, element chips, findings in the margin), verified: no method returns
  an IR's elements with their kinds, addresses and lines; `ir.refs` gives lines for one element only (plan 11.3).
- Does today: parses the YAML `ir.read` served (`ide-core/src/yaml.rs`, `saphyr-parser`), with addresses as `ir.edit`
  resolves them (`src/core/spec/reviser.ts`, `resolve`); decision 0007. A finding is placed on the first element whose name
  is its `element`, else on line 1.
- Proposed: `ir.outline {id}` → `[{address, kind, name, line, endLine, topLevel}]`.
- Re-alignment: the outline comes from the engine; `yaml.rs` keeps only the side buffer's text, or goes if the engine also
  serves an element's YAML.

### F-18: `ir.graph` gives only Mermaid text
- Kind: missing field. Found in: I4, IR view (Graph), verified: each graph is `{id, title, diagram, mermaid}`
  (`src/server/rpc.ts`, `ir.graph`).
- Does today: reads nodes and edges back from the two Mermaid forms the engine writes (`ide-core/src/ir.rs`,
  `parse_mermaid`) and lists them; the drawn graph waits for the canvas (I7, the owner's choice, 2026-12-14).
- Proposed: `nodes: [{id, label, kind}]` and `edges: [{from, to, label}]` beside `mermaid`.
- Re-alignment: `parse_mermaid` goes; the canvas of I7 takes the structured graph.

### F-19: `ir.edit` writes the value back in its own style
- Kind: behaviour (document). Found in: I4, verified live: an element typed in flow style
  (`{id: loaded, title: Shown, …}`) is written by the engine in block style (`ide-core/tests/ir_live.rs`).
- Does today: re-reads the file after an applied edit, so the person sees the engine's text; nothing is lost but the style.
- Proposed: keep the style of the value replaced, or say in `ir.edit`'s doc that the engine formats the value.

### F-20: `generate.plan` does not say which units are tests
- Kind: missing field. Found in: I5, verified: `generate.plan` gives `{unit, path, writer, state}` per unit
  (`summaryOf`, `src/core/generate/write.ts:229`); the pack's `test: true` (`packs/*/pack.yaml`) is not served. Every test
  unit of both packs is template- or data-written today.
- Needs: plan 7.6 and decision 0003: a test is never editable by hand.
- Does today: a template or data unit is editable for a code flow with the drift warning, and the warning says the engine
  does not tell whether it is a test; the engine's answer to the flow stands (`ide-core/src/code.rs`, `editable`). A unit
  the engine marks `test: true` is refused, so the rule lights up when the field arrives.
- Proposed: `test` (and `hosted`) in each unit of `generate.plan`.
- Re-alignment: none in the IDE beyond removing the warning line.

### F-21: No provenance of a generated file
- Kind: missing method. Found in: I5, inspector (plan 7.6 "Provenance tab", "Open the IR element").
- Does today: shows the unit, writer and state from `generate.plan`, the header line as the engine wrote it, the version
  and the snapshot. The lock's model and writer details and the IR element a unit reads are not shown, and "Open the IR
  element" is not offered: the IDE would have to parse the unit ID or the header (`ide-ui/src/codeview.rs`,
  `code_provenance`).
- Proposed: `generate.unit {target, path}` → `{unit, writer, test, ir, version, element: {id, address}, lock: {model,
  content, input, origin}}`.
- Re-alignment: the Provenance tab reads it and links the element into the IR view (I4's `ir-edit` jump).

### F-22: `hand.list` gives neither the cap nor the owners' cap decisions
- Kind: missing field. Found in: I6, verified: `hand.list` returns `{records, counts}` (`handStatus`; `handCounts`,
  `src/core/hand/hand.ts`); the cap is `limits.personUnits` of the project's config (`capOf`, `src/core/hand/record.ts:175`),
  and a signed `hand.cap` decision is kept in the target's hand file (`hand.caps[ir]`), neither served.
- Needs: plan 7.8, "the count against `limits.personUnits`", and showing that an owner lifted the cap.
- Does today: counts kept units per IR from the records against 2, the engine's default (`ide-core/src/hand.rs`,
  `DEFAULT_CAP`); a cap accepted in this session is shown as accepted from `hand.cap`'s answer, and after a restart it
  shows over the cap again although G4 no longer waits on it.
- Proposed: `hand.list` gives `cap` and, per target, `caps: {<ir>: {count, by, at}}`, or `{ir, units, cap, accepted}` per IR.
- Re-alignment: `DEFAULT_CAP` and the session memory go.

### F-23: No storyboard projection: the canvas reads the IR's YAML
- Kind: missing method. Found in: I7, as the plan asks ("write the follow-ups for every datum the canvas had to derive by
  parsing YAML"). `ir.read` serves text only; `ir.graph` serves Mermaid (F-18); `ir.views` serves the expected trees per
  scenario step. The IDE converts the YAML to JSON (`ide-core/src/yaml.rs`, `to_json`) and reads
  (`ide-core/src/storyboard.rs`):
  - from a composition: `app.name`; `requires[].{ir, as}` (alias to IR); `features[].{id, feature, title}`;
    `entry.{to, title}` and `navigation[].{id, from, to, title}`, whose `alias.Entry` references the IDE splits on the
    first dot to find the feature (an ID parsed, against plan 0.4 point 7, for want of a resolved reference);
  - from a feature: `title`; `screens[].{id, title}`; `screens[].viewState.states[].id`; `screens[].view.nodes` recursively
    through `children`, with `kind`, `text`/`title`/`value`/`id` for the label and `visibleWhen` for "conditional";
    `navigation.routes[].{id, from, to, kind, title}`; `navigation.entries[].{id, screen}`;
  - the address of each element for the IR view's reveal (`screens/<id>`, `navigation/routes/<id>`, `features/<id>`,
    `entry`, `navigation/<id>`), built by the IDE on the engine's `ir.edit` address rules;
  - which `ir.check` diagnostics belong to which IR, by matching `file` to the IR's `path`.
- Proposed: `ir.story {composition?}` → `{app, features: [{ir, alias, title, address, entries: [screen], screens: [{id,
  title, address, states, view: [{id, kind, label, depth, conditional}]}], routes: [{id, from, to, kind, title,
  address}]}], links: [{from?, to, title, address}], problems: [{ir, address, message}]}`, with references resolved.
- Re-alignment: `storyboard.rs` reads the projection; `yaml::to_json` and the alias split go.

### F-24: No place in the project for storyboard positions
- Kind: missing place (plan 10, item 4). Found in: I7: positions a person moves are kept in the IDE's data folder by
  project root and IR id (`ide-canvas/src/positions.rs`), as plan 7.7 asks, so they do not travel with the repository.
- Proposed: a project-level sidecar the engine owns (e.g. `.sherpa/views/storyboard.json`) with a write method, or a
  statement that layout is personal.

### F-25: Engine start and the first reads take 2–3 s on a project it has not opened
- Kind: behaviour (performance). Found in: I9, the budget of plan 8.1, measured on the packaged app with the built engine
  (`dist/`), Apple silicon, 3 runs on fresh copies of the sample (`docs/ide/reports/I9/budget.json`, the logs' timings):
  - the IDE's window is drawn at 0.2–0.3 s; the engine answers `rpc.hello` about 0.8–1.2 s later (Node, loading
    `dist/`, the handshake);
  - `workspace.state` with `inbox.list` and `approvers.list` takes 1.1–1.6 s on a fresh copy, and less on a project it has
    opened before (the whole start is then 2.1–2.3 s);
  - `drift.check` hashes every generated file on the engine's one thread (1.45 s by the CLI on a fresh copy, 0.7 s
    after), and reads sent beside it wait behind it.
- Needs: the tree within 3 s of start (plan 8.1). Measured: 3.14–3.37 s on a first open, 2.14–2.28 s when reopened.
- Does today: reads the state first and draws the tree, then asks for `drift.check` and adds the drift marks
  (`ide-core/src/session.rs`, `load`), so the tree never waits for the hashing.
- Proposed: a profile of `serve`'s start; `drift.check` that reuses hashes of files unchanged since (size and time), or
  runs off the thread that answers reads; `workspace.state` cheaper on a first read.
- Re-alignment: none in the IDE; the budget check (`cargo xtask budget`) shows the gain.

### F-26: No installable engine for the packaged IDE
- Kind: document / packaging. Found in: I9 (plan 11.13), verified: the engine's package is private (`docs/sherpa.md`
  §9.1; `package.json` has `"private": true`), so a person with the packaged app must clone this repository, run
  `npm install && npm run build`, and point the IDE at it (the setting, or `npm link` for a `sherpa` on the `PATH`).
- Does today: discovery (plan 7.1) and `ide/README.md` say how; the app built on this machine finds the repository it was
  built in.
- Proposed: a published `sherpa` package (or a release archive with `dist/` and its `node_modules`), so the IDE's
  discovery finds `sherpa` on the `PATH`.
- Re-alignment: the README's install section shrinks to one command; nothing else changes.

## Documents

### F-D1: `ir.edit` on a frozen IR
- Verified: `rpc.ts` and `docs/protocol.md` say "a frozen IR gets a new version first"; `api.irEdit` refuses it ("open a new version first", `src/core/api.ts:240`). The IDE follows the code: no edit on a frozen file, `ir.bump` first.

### F-D2: The `diff` parameter of `flow.start`
- Verified: `rpc.describe` says only "code: the diff, as text" (`src/server/rpc.ts:213`); that the edit must already be on disk and that paths are relative to the target's root is only in `docs/sherpa.md` §6.4 and `docs/ide-guide.md` §3 (plan 11.12).

### F-D3: The states of generated code
- Verified: `UnitState` (`src/core/generate/write.ts:131`) has `current`, `revalidate`, `stale`, `stub`, `missing`, `edited`, `person`, `needs-revalidation`, `in-change`, and drift adds `unknown`. Plan 7.8 lists five. The IDE shows every state the engine gives, with the engine's message.

### F-D5: `rpc.hello`'s `protocol` parameter
- Verified: its doc says `"1.0" or "1.0.0"` (`src/server/rpc.ts`, `rpc.hello`); the server speaks 1.1.0 and the IDE sends `"1.1"`, which it accepts. The text predates 1.1.

### F-D4: Template-written units and flow B
- Verified: the token rung reads the person's edit back from units the pack writes from templates (`src/core/change/token.ts`), and nothing in `src/core/backport/` or `src/core/change/` refuses an edit of a template unit; only `hand.adopt`/`hand.declare` refuse them (`adoptable`, `src/core/hand/hand.ts:37`). The plan's 7.6 rule "template units not editable" would block I5's token route; the IDE allows the edit for a code flow and lets the engine answer (decision 0003).

## Still to verify (plan 11, candidates)

- 11.3: verified in I4: F-17.
- 11.4: no project place for storyboard positions: by design of the plan (IDE data folder); to write in I7.
- 11.8: real keys and a solo mode: open in `docs/followups.md`.
- 11.9: the stalled spec flow (Appendix A, suspect 1); `park` equal to `close` is verified (`flow.decide`'s doc, `src/server/rpc.ts:317`).
- 11.10: whether the engine runs on Linux and Windows: macOS verified in I0; Linux and Windows are not run for now (decision 0005), and wait for a manual run of the workflow with `platforms = all`.
- 11.13: the engine's package is private: written as F-26 in I9.
