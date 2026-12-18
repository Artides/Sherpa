# 14 Protocol (`PROTO`)

> **SP-D, drafted 2026-12-18; recommendations taken under decision 0210.** The owner waived the SP-D review stop (0210): every open question below is answered by its recommendation so that M9 can be built, and the owner reviews them before M11. The questions, each marked "Decided 2026-12-18 (0210): the recommendation.":
>
> - **Q-PROTO-1** Reads never write the check cache; writes refresh it (resolves FS-IR-83 against FS-PRIN-13).
> - **Q-PROTO-2** The server's socket and its description live under a new machine path `.sherpa/run/` (an addition to [01-records.md](01-records.md)'s map), or in the user's runtime folder when the path is too long.
> - **Q-PROTO-3** Two transports only: standard input and output, and a Unix file socket; no WebSocket, no TCP.
> - **Q-PROTO-4** Every non-zero exit is a JSON-RPC error whose `data` carries the exit and whatever the call produced; a wait (exit 3) is an error too.
> - **Q-PROTO-5** Reads during a write answer from disk, crash-consistent, instead of from an in-memory snapshot.
> - **Q-PROTO-6** Events are kept in memory, the last 10 000 per server; `rpc.since` past them, or across a restart, answers `gap`.
> - **Q-PROTO-7** JSON-RPC batches are accepted as the standard says.
> - **Q-PROTO-8** The CLI has no short forms: every command is its method's name; `drift --restore` is spelled `sherpa drift restore`.
> - **Q-PROTO-9** The server never writes without a call; `inbox.notify` runs only when a client calls it.
> - **Q-PROTO-10** A brief's open question is answered outside a flow by a new recorded answer, `brief.answer` (E10's Q-1 at G5).
> - **Q-PROTO-11** `file.read`, `file.provenance` and `file.engine` stay, with limits.
> - **Q-PROTO-12** The `gc` limits are named `gc.cacheDays`, `gc.cacheSize` and `gc.runLogDays` in the person's settings.
> - **Q-PROTO-13** The generated reference is written to `docs/rewrite/protocol.md` until M11 moves it to `docs/protocol.md`.

## Purpose

Every use case of the engine is one method of one table. The table gives the two fronts, the command line and JSON-RPC, the same names, parameters, results and exits; it gives the server's events and errors, the CLI's grammar and usage text, and the generated reference. This file fixes the table and its properties, how reads and writes behave on the wire, the exits and errors, the events and their replay after a dropped connection, the local-only server, the CLI grammar, retention (`gc`), and the reads that no other file defines.

## Concepts

- **Project, person, engine, model, tool, act:** [README.md](README.md) §Words. **Read, write, exit codes:** [00-principles.md](00-principles.md) FS-PRIN-13, FS-PRIN-18. **Record, machine file, record ID, value hash, writer lock, apply, settings folder:** [01-records.md](01-records.md). **Flow, wait, act, packet, question, stub:** [08-flows.md](08-flows.md).
- **Method:** one use case, named `<group>.<verb>` (`flow.next`) or with one word (`gc`). Each method is declared once in the **method table** with: its name; whether it is a **read** or a **write**; whether it is **long**; whether it is an **act**; whether it takes **`base`**; its parameters, its result and its exits; and its command-line operands.
- **Long:** a write that may run model calls, tools or many steps, or a read that may take longer than FS-PROTO-06's bound. A long call is cancellable, and a long write sends progress.
- **Act method:** a write that records a person's act ([FS-PRIN-09](00-principles.md), [13-targets-release.md](13-targets-release.md) FS-REL-16): it names the person, is bound to what they were shown, and is signed when the project signs.
- **`base`:** the version of a file a client read, given back with a write that depends on it (FS-PROTO-08). The **version** of a file is the SHA-256 of its bytes, written `sha256:<hex>` ([01-records.md](01-records.md) FS-REC-13).
- **Front:** the command line (`sherpa …`) or JSON-RPC 2.0 through the server.
- **Server:** the process started by `sherpa serve` on one project; it answers JSON-RPC on standard input and output or on its socket (FS-PROTO-13). **Connection:** one client's channel to the server. **Call:** one request being answered; the server gives each call an ID unique within its epoch.
- **Event:** a notification the server sends to its connections (FS-PROTO-25). **Seq:** an event's number, from 1, one more for each event the server sends. **Epoch:** an ID the server draws when it starts; seqs are compared only within one epoch.
- **Scoped call:** a call that names a flow living in a worktree, and so runs on that worktree ([08-flows.md](08-flows.md) FS-FLOW-62).

## Rules

### The method table

#### FS-PROTO-01 One table gives both fronts, the events, the errors and the reference

Every method the engine has is declared exactly once in the method table. From that one declaration come: the JSON-RPC method and its parameter and result types; the command and its operands and options (FS-PROTO-30); its usage text; its entry in `rpc.describe` (FS-PROTO-21); and its entry in the generated reference (FS-PROTO-41). No method is reachable on one front only, except `rpc.hello`, `rpc.describe`, `rpc.since` and `rpc.cancel` (the server's own) and the command `serve` (which starts the server). A method's parameters are the same on both fronts, with the same names, types and defaults.

- **Source:** plan §3.13 (each method declared once; `rpc.describe`, the CLI grammar, usage text and `docs/protocol.md` come from the table); principle FS-PRIN-18; old docs `docs/protocol.md` §12 (generated sections).
- **Acceptance:**
  - `fs_proto_01_every_front_comes_from_the_table`: *Given* the method table, *when* `rpc.describe`, the CLI's command list and the generated reference are listed, *then* each holds exactly the table's methods (but the four `rpc.*` methods, which have no command), with the same parameters.

#### FS-PROTO-02 The methods

The table holds exactly these methods. **R** read, **W** write; flags: **L** long, **A** act, **B** takes `base`. "Defined" names the rule that specifies what the method does; this file adds only the wire.

| Group | Method | Kind | Defined |
|---|---|---|---|
| Server | `rpc.hello`, `rpc.describe`, `rpc.since`, `rpc.cancel` | R | FS-PROTO-20, -21, -27, -09 |
| Project | `init` | W | [01](01-records.md) FS-REC-02, FS-REC-03 |
| | `workspace.state` | R | FS-PROTO-34 |
| | `check` | R L | FS-PROTO-35 |
| | `gc.plan` · `gc` | R · W | [01](01-records.md) FS-REC-19, FS-REC-20; FS-PROTO-39 |
| | `records.normalize` | W | FS-PROTO-40 |
| | `hook.install` | W | [09](09-generation.md) FS-GEN-19 |
| Brief | `brief.read` | R | FS-PROTO-36 |
| | `brief.answer` | W A | FS-PROTO-38 |
| Flows | `flow.start` | W A | [08](08-flows.md) FS-FLOW-01, -02, -60, -61 |
| | `flow.status`, `flow.show`, `flow.cost`, `flow.packetText`, `flow.briefDiff`, `flow.preview` | R | [08](08-flows.md) FS-FLOW-07, -70; [07](07-gates.md) FS-GATE-48; [05](05-interview-brief.md) FS-BRIEF-41; [08](08-flows.md) FS-FLOW-20; FS-PROTO-36 (`flow.show`) |
| | `flow.next` | W L | [08](08-flows.md) FS-FLOW-09 |
| | `flow.answer`, `flow.review`, `flow.ready`, `flow.propose`, `flow.accept`, `flow.amend`, `flow.intent`, `flow.confirm`, `flow.acceptScenarios`, `flow.greenLight`, `flow.decide`, `flow.resume`, `flow.rebase` | W A | [05](05-interview-brief.md), [08](08-flows.md) |
| Inbox | `inbox.list` · `inbox.notify` | R · W | [08](08-flows.md) FS-FLOW-68, FS-FLOW-69 |
| Gates | `gate.results`, `verdict.read` | R | [07](07-gates.md) FS-GATE-05; FS-PROTO-37 |
| | `gate.run` | W L | [07](07-gates.md) FS-GATE-05; [13](13-targets-release.md) FS-REL-34 |
| | `gate.approve` (G5 only), `finding.decide` | W A | [13](13-targets-release.md) FS-REL-42; [07](07-gates.md) FS-GATE-14 |
| IR | `ir.read`, `ir.refs`, `ir.vectors`, `ir.views`, `trace.matrix` | R | FS-PROTO-36; [02](02-ir.md) FS-IR-68 (refs); [04](04-semantics.md) FS-SEM-38, FS-SEM-43; FS-PROTO-37 |
| | `ir.check`, `ir.replay` | R L | [02](02-ir.md) FS-IR-83, FS-IR-76 |
| | `ir.outline`, `ir.diagrams`, `ir.diagram`, `ir.diagramText`, `ir.storyboard`, `diagram.positions` | R | [15](15-diagrams.md) |
| | `diagram.layout` | W B | [15](15-diagrams.md) |
| | `vectors.write`, `walks.write` | W | [04](04-semantics.md) FS-SEM-41 |
| Generation | `generate`, `generate.cold`, `generate.coldProof` | W L | [09](09-generation.md) FS-GEN-20, FS-GEN-39, FS-GEN-40 |
| | `generate.reuse`, `drift.restore` | W | [09](09-generation.md) |
| | `generate.plan`, `drift`, `hand.list`, `file.read`, `file.provenance`, `file.engine` | R | [09](09-generation.md) FS-GEN-12, FS-GEN-17; [08](08-flows.md); FS-PROTO-36 |
| | `replay` | R L | [09](09-generation.md) FS-GEN-42 |
| Packs | `pack.list`, `pack.check`, `library.surface` | R | [10](10-packs.md); [13](13-targets-release.md) FS-REL-32 |
| | `pack.install` | W | [10](10-packs.md) FS-PACK-02 |
| Targets and release | `target.show`, `release.show`, `release.packetText`, `delivery.show`, `approvers.list` | R | [13](13-targets-release.md); FS-PROTO-36 (`release.packetText`) |
| | `target.link`, `target.unlink` | W A B | [13](13-targets-release.md) FS-REL-08, FS-REL-25 |
| | `target.secret`, `approvers.simulate`, `approvers.trust` | W | [13](13-targets-release.md) FS-REL-12, -22, -21 |
| | `target.check`, `run` | W L | [13](13-targets-release.md) FS-REL-43, FS-REL-45 |
| | `release.cut`, `approvers.sign` | W A | [13](13-targets-release.md) FS-REL-26, FS-REL-20 |
| G0 | `eval.check`, `eval.calibration` | R | [12](12-eval.md) |
| | `eval.run`, `eval.canary`, `eval.stability` | W L | [12](12-eval.md) |
| | `eval.accept` | W A | [12](12-eval.md) |

`target.link` and `target.unlink` are acts only when they write the release record (FS-REL-25); otherwise they record no act. A method added later is added to this table first.

> **Note 2026-12-18 (M9, part 3): the wire parameters follow the defining rule.** Where the defining file gives a method's parameters, the table takes them: `target.show {target?, app?, env?}`, `target.link {target, set, app?, machine?, key?}`, `target.unlink {target, fields, app?, key?}`, `target.secret {target, field, ref}`, `target.check {target?, app?, env?, online?}`, `run {target, app?}`, `release.cut {app, version?}` (both operands; without `version` it exits 3 with `release/version-needed` showing the head and the least version), `library.surface {app, target}`, `approvers.trust {root}`, `approvers.sign {add?, remove?, key?}` ([13](13-targets-release.md)); `generate.reuse {target, from}` and `generate.coldProof {target, k?, n?, units?}` ([09](09-generation.md)); `pack.install {target, force?}` ([10](10-packs.md) FS-PACK-02). `gate.run` keeps `{gate, subject?, target?}` and adds `online`; for G5 `subject` is 13's `artifact`, `<composition>@<target>[:<env>]`. `gate.approve` is `{gate, subject, packet, key?}`, `gate` and `subject` its operands (07 FS-GATE-06 writes `gate approve G2 lend.loans`). `approvers.sign`'s `add` is `[{id, name, key}]` with `key` the path of a public key file read by the engine, because a public key line may not travel as a parameter (FS-PROTO-04); an added ID already listed or a removed ID not listed is `approvers/person` (exit 2), a version that lists nobody `approvers/empty` (exit 5), and a version whose signer the chain does not accept is taken back and refused. A method that names an app takes the project's only composition when `app` is omitted, and is refused with `app/needed` (exit 2) when there are several. The engine's packs are embedded in the `sherpa` binary at build time; `pack.list` lists them beside the installed ones and says, per installed pack, whether its pack hash equals the engine's (`engine: true`).

> **Note 2026-12-18 (M9, part 3): readings of the adapters.** `ir.views` gives, per written scenario and walk, each step's `{step, screen, state, view}` from the stored oracle of a frozen feature and from the computed one of a draft; another kind of file is `views/not-a-feature` (exit 2). `vectors.write` and `walks.write` refuse a draft with `oracle/draft` and a file without that oracle with `oracle/not-held` (both exit 5). `flow.briefDiff`'s default `from` is the brief the flow's confirmation readied, else the first brief of its packets, else the current one. `eval.calibration` groups the answers per calibration file, role (the gate when the entry names no role), check, tier and model; "against" is `change` (`no` for the evaluator and the policy); the share answered against a rule the person named is not computed yet. `file.engine` gives a model unit's bytes only from the unit cache under the plan's key, else `unknown`. `generate` runs each target in turn, each applied all or nothing, and exits with the worst target's exit (refused, then cancelled, then failed, then waits). `hand.list` gives, per target, the person units record with each unit's state in the plan.

> **Note 2026-12-18 (M9, part 3): what is not bound yet.** `gate.run` on G1 to G4 on a person's command answers `method/unbound`: the engine runs those gates only as flow steps so far, and 07 does not say which brief and drafts a G2 run outside a flow rests on. `eval.run`, `eval.canary`, `eval.stability` and `eval.accept` answer `method/unbound`: a production suite run needs the reference app as case material and its scripts (M10), and the canary, stability and acceptance have no engine function yet. Flow acts record no signature yet: only the release acts (`gate.approve`, `release.cut`, `target.link` and `target.unlink` with `app`, `approvers.sign`) take `key` to the engine.

> **Note 2026-12-18 (M10):** `gate.run` on G1 to G4 is bound as 07 FS-GATE-05's M10 note reads it; flow acts take `key` and are signed in a project that signs (13 FS-REL-19's M10 note); `flow.start` takes `worktree` (08 FS-FLOW-61's M10 note); `target.secret` takes `prompt` on the command line (13 FS-REL-12's M10 note).

- **Source:** the acts and reads of [05](05-interview-brief.md)–[13](13-targets-release.md) and [15](15-diagrams.md); plan §7.6 (the reads the IDE relies on, the acts); old docs `docs/protocol.md` §12 (99 methods; the retired ones are listed in Deliberate differences).
- **Acceptance:**
  - `fs_proto_02_table_lists_exactly_these_methods`: *Given* the method table, *when* its names, kinds and flags are listed, *then* they equal the table above, row for row.

#### FS-PROTO-03 Parameters are named, typed and checked before anything runs

A call's parameters are one JSON object of named members; positional parameters are refused. Before a call is queued, its parameters are checked against the method's declaration: a missing required parameter, a member of the wrong type, a value outside its allowed set, or an unknown member is refused (`rpc/params`, exit 2) naming the parameter, and nothing runs. Record IDs are checked by [FS-REC-10](01-records.md) (`id/malformed`, exit 2). A path parameter is relative to the project's root (or the scoped worktree's); a path that leaves it, after resolving `..` and links, is refused (`path/outside-root`, exit 2).

- **Source:** old docs `docs/protocol.md` §3 (named parameters, `-32602` naming the parameter, paths relative to the root); [01-records.md](01-records.md) FS-REC-10.
- **Acceptance:**
  - `fs_proto_03_unknown_parameter_is_usage`: *Given* the server, *when* `flow.status` is called with `{id: <a flow>, verbose: true}`, *then* the answer is an error with `rule: rpc/params` naming `verbose` and `exit: 2`, and no event but `log` is sent.
  - `fs_proto_03_path_outside_root_is_refused`: *Given* the server, *when* `file.read` is called with `../outside.txt`, *then* it exits 2 with `path/outside-root` and nothing is read.

#### FS-PROTO-04 What no parameter may carry

No method takes, as a parameter: the content of an IR element to write ([FS-PRIN-02](00-principles.md)); the content of a brief entry to write ([05-interview-brief.md](05-interview-brief.md) FS-BRIEF-09); a secret's value ([FS-PRIN-16](00-principles.md), [13-targets-release.md](13-targets-release.md) FS-REL-12); or key material. A parameter value that holds key material (a private key's armour, `PRIVATE KEY`, a public key line, a line break in a `key` path) is refused before anything runs (`rpc/key-material`, exit 2), on both fronts.

- **Source:** principles FS-PRIN-02, FS-PRIN-11, FS-PRIN-16; old docs `docs/protocol.md` §7 (key material in `key` refused before anything runs).
- **Acceptance:**
  - `fs_proto_04_key_material_is_refused`: *Given* a project with `signing: ssh`, *when* `flow.answer` is given with a `key` holding a private key's armour, *then* it exits 2 with `rpc/key-material`, nothing is written, and the key's text appears in no log or event.
  - `fs_proto_04_no_parameter_carries_content`: *Given* the method table, *when* every parameter's declared kind is listed, *then* none is IR element content, brief entry content, a secret value or key material.

### Reads and writes on the wire

#### FS-PROTO-05 A read writes nothing, not even a cache

A method declared a read changes no byte under the project, its worktrees and the settings folder, on either front ([FS-PRIN-13](00-principles.md)): no committed record, no machine file, no cache. In particular a read never writes the check cache ([02-ir.md](02-ir.md) FS-IR-83): it reads it when present and computes in memory what it lacks; every write that checks the project refreshes the cache. A read takes no lock. The server's own files (FS-PROTO-14) are written only when it starts and stops.

- **Source:** principle FS-PRIN-13; Q-PROTO-1; plan §4.2 ("a file-system snapshot before and after every `READS` method is identical").
- **Acceptance:**
  - `fs_proto_05_every_read_writes_nothing`: *Given* Lend in the middle of E01 and again after E09, *when* every read method of the table runs with valid parameters on both fronts, *then* a snapshot of the project (machine files included) and of the settings folder is identical before and after each.
  - `fs_proto_05_check_cache_is_written_by_writes_only`: *Given* Lend with an empty check cache, *when* `ir.check` runs, *then* the cache stays empty; *and when* `flow.next` runs a step that checks the project, *then* the cache holds the checked files' entries.

#### FS-PROTO-06 Reads never wait, and answer in under 200 ms during a long write

A read is answered at once, on either front, whatever write runs: it never waits for the writer lock or the server's queue. It reads what is on disk. Because every file is written whole ([FS-REC-15](01-records.md)), every multi-file change is journaled or ordered so that a stop leaves a resumable state ([FS-REC-17](01-records.md), [08-flows.md](08-flows.md) FS-FLOW-66), a read during a write answers exactly what it would answer had the write stopped at that point; a pending apply is reported (`apply/pending`). On the reference app, every read not marked long answers in under 200 ms while a long write runs on the same project.

> **Note 2026-12-18 (M9, part 3): how a read reports a pending apply.** `workspace.state` carries `applyPending` (true while `.sherpa/apply/` holds a staged or journaled apply), and `flow.status` adds `applyPending: true` while one is pending (the member is absent otherwise). Apart from that member, a read at any stop of the apply answers the state before it. `fs_proto_06_read_during_apply_is_before_or_pending` stops E01's apply at every failpoint site in turn (`apply.copy`, `apply.checked`, `apply.journal` among them) over the server.

- **Source:** principle FS-PRIN-13; plan §5 (M9 acceptance: "a read answers in under 200 ms during a long write"), §7.6 ("reads never block"); Q-PROTO-5.
- **Acceptance:**
  - `fs_proto_06_reads_answer_in_200_ms_during_a_long_write`: *Given* Lend during E01's apply with a tool recording whose build takes 5 seconds, *when* `flow.status`, `workspace.state`, `inbox.list`, `ir.read`, `ir.outline` and `ir.diagram` are each called 20 times over the server while it runs, *then* every answer arrives in under 200 ms and none is an error.
  - `fs_proto_06_read_during_apply_is_before_or_pending`: *Given* E01's apply stopped at each of its failpoints in turn, *when* `flow.status` and `workspace.state` are read at each stop, *then* each answer is the state before the apply, or the same state with `apply/pending` reported, never a mix.

#### FS-PROTO-07 One writer: the queue and the lock

The server runs its writes one at a time, in the order the calls arrived over all its connections; a failed write does not stop the next. Each write takes the project's writer lock ([FS-REC-16](01-records.md)) when its turn comes and releases it when it ends, so a CLI or another process may write between two of the server's writes. A write that finds the lock held, by any process, does not wait: it ends with exit 4 (`write/locked`) naming the holder ([FS-PRIN-15](00-principles.md)). A scoped call takes the lock of the worktree it runs on.

> **Note 2026-12-18 (M9, part 3):** in `fs_proto_07_cli_write_during_server_write_is_locked`, "the project shows only the server's changes" is read as: the project after both calls is byte-identical (the server's own description aside) to the same `flow.next` run alone on a fresh copy of the same starting state, and the refused CLI call changed no byte.

- **Source:** principle FS-PRIN-15; [01-records.md](01-records.md) FS-REC-16 (the server takes the lock per write); old docs `docs/protocol.md` §3 (one queue, in arrival order, a failed call does not stop the next); [08-flows.md](08-flows.md) FS-FLOW-62, FS-FLOW-63.
- **Acceptance:**
  - `fs_proto_07_writes_run_in_arrival_order`: *Given* two connections, *when* the first sends `flow.answer` and the second `flow.next` on the same flow before the first is answered, *then* the answer is recorded before the step runs, and the step's `stage` events come after the answer's.
  - `fs_proto_07_cli_write_during_server_write_is_locked`: *Given* the server running E01's `flow.next`, *when* the CLI runs `flow answer` on the same project, *then* the CLI exits 4 with `write/locked` naming the server's call, and the project shows only the server's changes.
  - `fs_proto_07_server_write_during_cli_write_is_locked`: *Given* a CLI `flow next` holding the lock, *when* a client calls `flow.answer` over the server, *then* the answer is an error with `exit: 4` and `rule: write/locked`, and the next write the server takes after the CLI ends succeeds.

#### FS-PROTO-08 `base` refuses a write on a version the client did not see

A write declared with `base` takes, optionally, the version of the file it changes as the client last read it. When the call's turn comes, the engine compares it with the file's current version; when they differ, the call is refused (`base/stale`, exit 5) with the file, the given and the live version, and nothing runs. Without `base` there is no such check. Act methods bound to a packet compare the packet's hash instead ([FS-PRIN-09](00-principles.md)); reads that return a file return its version.

- **Source:** old docs `docs/protocol.md` §3 (versions, `base`, `-32001` with artifact, base, live); plan §7.6 ("every write method that depends on what the person saw takes `base` or a packet hash").
- **Acceptance:**
  - `fs_proto_08_stale_base_is_refused`: *Given* two clients that read `.sherpa/views/layout.yaml` at the same version, *when* both call `diagram.layout` with that `base`, *then* the first is written and the second exits 5 with `base/stale` naming the file and both versions.

#### FS-PROTO-09 Long calls are cancellable and report progress

A long call can be cancelled with `rpc.cancel {request}` (a request of the same connection, by its JSON-RPC ID) or `rpc.cancel {call}` (any call, by the server's call ID), and on the command line by an interrupt (SIGINT). `rpc.cancel` answers `{call, state}` with the state the call had: `queued`, `running` or `done`. A queued call never starts and is answered with exit 4 (`call/cancelled`, `started: false`). A running call stops as [11-models.md](11-models.md) FS-MODEL-29, [09-generation.md](09-generation.md) FS-GEN-44 and [08-flows.md](08-flows.md) FS-FLOW-58 say, and is answered with exit 4 (`started: true`). A done call is not changed. A cancel is never a failure; the same call sent again resumes from the caches. A long write sends `progress` events (FS-PROTO-26).

> **Note 2026-12-18 (M9, part 3):** the `sherpa` binary installs its interrupt handler through `sherpa_cli::interrupt_cancels`, which cancels the running call's signal. `fs_proto_09_interrupt_on_the_cli` raises a real SIGINT in a process running `sherpa flow next` through that handler and `sherpa_cli::run`, on E01's step that builds (the engine's test `Lab`, paused in its build): a separate `sherpa` process could only reach that step with model and tool recordings of E01, which are M10's. The interrupted step exits 4 (`call/cancelled`) and leaves the project byte-identical to before it.

- **Source:** plan §3.5, §3.13 (per-call cancel); decisions 0114 as amended, 0121 (cancellation and progress); old docs `docs/protocol.md` §4; FS-MODEL-29, FS-FLOW-58.
- **Acceptance:**
  - `fs_proto_09_queued_call_never_starts`: *Given* a running `flow.next` and a queued `generate` on another connection, *when* the queued call is cancelled, *then* `rpc.cancel` answers `queued`, the call is answered with exit 4 and `started: false`, and nothing of it ran.
  - `fs_proto_09_running_step_stops_with_exit_4`: *Given* E01's apply running over the server, *when* it is cancelled after its first tool run, *then* the call is answered with exit 4, the project is byte-identical to before the apply, and the same `flow.next` sent again applies with no model call.
  - `fs_proto_09_interrupt_on_the_cli`: *Given* `sherpa flow next` running E01's apply, *when* the process gets SIGINT, *then* it exits 4 and the project is as in the previous scenario.

### Exits and errors

#### FS-PROTO-10 A result means exit 0; every other exit is an error that keeps what the call produced

Over JSON-RPC, a call is answered with a `result` exactly when its exit is 0. Every other exit is a JSON-RPC `error` whose `data` holds: `exit`; `rule`, the diagnostic rule that decided the exit; its `params`; and `result`, the value the call would have returned when it produced one (a flow's status with `waiting` for exit 3, the diagnostics of a failed check for exit 1). The error code is −32000 minus the exit (−32001 failed, −32002 usage, −32003 waits, −32004 paused, locked or cancelled, −32005 refused), except the four JSON-RPC standard errors, which keep their codes and have exit 2: −32700 a message that is not JSON (`rpc/parse`), −32600 not a JSON-RPC 2.0 request (`rpc/request`), −32601 no such method (`rpc/method`), −32602 bad parameters (`rpc/params`). The error's `message` is the catalogue's text for the rule.

- **Source:** principle FS-PRIN-18 ("over JSON-RPC every error carries the same number in `data.exit`"); JSON-RPC 2.0 §5.1 (the reserved codes); Q-PROTO-4; old docs `docs/protocol.md` §8 (`data.exit`; a wait as an error with `data.waiting`).
- **Acceptance:**
  - `fs_proto_10_error_code_follows_the_exit`: *Given* one call per exit (a passing `ir.check`, a failing `drift`, an unknown parameter, a flow waiting for an answer, a held lock, a stale packet), *when* each is made over the server, *then* the first is a result and each other an error whose code is −32000 minus its exit (−32602 for the parameter) and whose `data.exit` is that exit.
  - `fs_proto_10_wait_keeps_the_status`: *Given* E01 waiting for an interview answer, *when* `flow.next` is called, *then* the error has `exit: 3`, and `data.result` equals the result `flow.status` gives on the CLI with `--json`.

#### FS-PROTO-11 The command line prints what the server answers

A command exits with the method's exit. With `--json`, standard output holds exactly one JSON value: the method's result when the exit is 0, otherwise the error's `data`; the two are byte-identical to what the server sends for the same call on the same project (canonical JSON, [01-records.md](01-records.md) FS-REC-08's layout). Without `--json`, standard output holds text from the message catalogue. Logs and diagnostics of the engine's own work go to standard error or a machine file, never to standard output; on the server's standard-input transport, standard output carries protocol messages only.

- **Source:** principle FS-PRIN-18; plan §3.13 (`--json` everywhere; logging never to stdout).
- **Acceptance:**
  - `fs_proto_11_json_output_equals_the_server`: *Given* Lend after E01, *when* `workspace.state`, `flow.status`, `inbox.list`, `drift` and `ir.diagrams` run with `--json` and over the server, *then* each pair of outputs is byte-identical.
  - `fs_proto_11_stdout_holds_no_log`: *Given* `sherpa serve --stdio` with logging at its most verbose, *when* a client runs E04 through it, *then* every line of standard output parses as a JSON-RPC message.

#### FS-PROTO-12 Every rule has one exit

Every diagnostic rule a call can end with has exactly one exit, declared in the message catalogue, and the CLI and the server take it from there. The rules this file adds: `rpc/parse`, `rpc/request`, `rpc/method`, `rpc/params`, `rpc/no-hello`, `rpc/version`, `rpc/key-material`, `path/outside-root`, `file/forbidden`, `file/too-large` (2); `call/cancelled`, `server/running` (4); `base/stale`, `rpc/secret`, `server/folder` (5).

- **Source:** principle FS-PRIN-18; plan §3.3 (each error carries its exit).
- **Acceptance:**
  - `fs_proto_12_every_rule_declares_its_exit`: *Given* the message catalogue, *when* every rule ID is listed, *then* each declares one exit in 1…5, and the rules of this file have the exits above.

### The server

#### FS-PROTO-13 The server is local only

The server listens on a Unix file socket on the person's machine, or answers on its standard input and output (FS-PROTO-16). It opens no network port of any family, listens on no TCP or UDP address, accepts no WebSocket, and has no option that would do so: an option naming a host, a port or a network address is refused (`rpc/params` on the command, exit 2). The socket file has mode 0600 and its folder mode 0700, owned by the person who started the server; a folder that exists with wider permissions or another owner stops the start (`server/folder`, exit 5). Nothing outside the machine can reach the server. A server reachable from the network, with authentication, would be a new decision.

- **Source:** decision 0210 (condition: "The server is local only. It listens on a file socket on the developer's machine, opens no network port, and nothing outside the machine can reach it"); Q-PROTO-3. Replaces plan §3.13's WebSocket with token, origin and loopback checks.
- **Acceptance:**
  - `fs_proto_13_server_opens_no_network_socket`: *Given* `sherpa serve` started on Lend, *when* the process's open sockets are listed, *then* it holds exactly one listening socket, of the Unix family, and none of an internet family.
  - `fs_proto_13_socket_is_owner_only`: *Given* the same server, *when* the socket and its folder are inspected, *then* the socket's mode is 0600, the folder's 0700, and both belong to the user who started it.
  - `fs_proto_13_network_options_are_usage`: *Given* the CLI, *when* `sherpa serve --port 0` or `sherpa serve --host 127.0.0.1` runs, *then* it exits 2 and no socket is created.
  - `fs_proto_13_wide_folder_is_refused`: *Given* the socket's folder already present with mode 0755, *when* `sherpa serve` starts, *then* it exits 5 with `server/folder` and listens nowhere.

#### FS-PROTO-14 Where the socket is, and how a client finds it

The server's socket is `.sherpa/run/server.sock` in the project when its absolute path fits the operating system's limit for a socket path; otherwise it is `<runtime folder>/sherpa/<hash12>.sock`, where the runtime folder is `$XDG_RUNTIME_DIR` when set, else the per-user temporary folder, and `<hash12>` is the first 12 hex digits of the SHA-256 of the project's absolute path. In both cases the server writes `.sherpa/run/server.json` (mode 0600): the socket's path, the process ID, the epoch, the protocol version and the engine's version and commit. `.sherpa/run/` is a machine path (Q-PROTO-2): git ignores it and `gc` never removes it while its server lives. When the server stops, it removes its socket and `server.json`.

- **Source:** decision 0210 ("a file socket in the project, or the user runtime dir"); Q-PROTO-2; [01-records.md](01-records.md) FS-REC-01, FS-REC-02 (the map; this adds a row).
- **Acceptance:**
  - `fs_proto_14_server_file_names_the_socket`: *Given* `sherpa serve` started on Lend in a short path, *when* `.sherpa/run/server.json` is read, *then* it names `.sherpa/run/server.sock`, which accepts a connection, and its mode is 0600.
  - `fs_proto_14_long_path_uses_the_runtime_folder`: *Given* Lend copied into a folder whose path is longer than the socket limit, *when* the server starts, *then* the socket is in the runtime folder under the project path's hash, `server.json` names it, and a client that reads `server.json` connects.
  - `fs_proto_14_stopped_server_leaves_nothing`: *Given* a server stopped by SIGTERM, *when* the project is listed, *then* neither the socket nor `server.json` remains.

#### FS-PROTO-15 Only the person who started the server may connect

On each new connection the server reads the peer's credentials from the operating system. A peer whose user ID is not the server's own is closed before any message is read or sent. Every act given over the server is therefore given by the person who owns the server's process, and is signed (when the project signs) on that machine with a key that is a path there ([FS-PRIN-11](00-principles.md)); key material never crosses the socket (FS-PROTO-04).

- **Source:** decision 0210 (nothing outside the machine reaches the server); old docs `docs/protocol.md` §7 (acts only from this machine); [13-targets-release.md](13-targets-release.md) FS-REL-17.
- **Acceptance:**
  - `fs_proto_15_other_user_is_closed`: *Given* the server and a connection whose peer credentials name another user ID, *when* the connection sends `rpc.hello`, *then* it is closed with no answer and no event names it.
  - `fs_proto_15_signed_act_over_the_server_verifies`: *Given* E11's copy and a client connected to its server, *when* E04's acts are given over the server with `key` as a path, *then* each act record verifies as one given on the CLI.

#### FS-PROTO-16 The standard-input transport

`sherpa serve --stdio` serves one connection on its standard input and output: the process that started it. It reads one JSON-RPC message per line and writes one per line, UTF-8, with no line break inside a message. When its input ends, it answers the calls already received, cancels the queued ones (exit 4), and exits 0. It creates no socket and writes `server.json` only to describe itself (with no socket path), so FS-PROTO-17 still finds it.

> **Note 2026-12-18 (M9, plan §3.1 amended):** because `sherpa serve` starts the server, the `sherpa` binary (`sherpa-cli`) ranks one layer above `sherpa-server`; the server never depends on the CLI.

- **Source:** plan §3.13 (stdio transport); old docs `docs/protocol.md` §1 (stdio; ends when the input ends and every call has been answered).
- **Acceptance:**
  - `fs_proto_16_stdio_ends_after_input`: *Given* `sherpa serve --stdio` sent `rpc.hello`, `flow.status` and `flow.next` and then end of input, *when* it runs, *then* it answers all three and exits 0.

#### FS-PROTO-17 One server per project

At most one server serves a project. A start on a project whose `server.json` names a live server stops with exit 4 (`server/running`) naming its process and socket. A socket or `server.json` left by a server that died is replaced. A worktree is served by its main tree's server ([08-flows.md](08-flows.md) FS-FLOW-62); `sherpa serve` on a worktree stops with `flow/not-mine` (exit 5) naming its main tree.

- **Source:** decision 0210 (one local server); [08-flows.md](08-flows.md) FS-FLOW-62; new.
- **Acceptance:**
  - `fs_proto_17_second_server_is_refused`: *Given* a running server on Lend, *when* `sherpa serve` starts again on Lend, *then* it exits 4 with `server/running` naming the first's process.
  - `fs_proto_17_dead_server_is_replaced`: *Given* a server killed with SIGKILL, *when* `sherpa serve` starts, *then* it serves on the same socket path.

#### FS-PROTO-18 Messages: JSON-RPC 2.0, one per line, batches as the standard says

On both transports, each message is one line of UTF-8 JSON. Requests, notifications and batches follow JSON-RPC 2.0: a batch is answered by an array of the answers of its requests, each handled as if sent alone in the batch's order; a notification (a request with no `id`) gets no answer. A message over 64 MiB is refused (`rpc/request`, exit 2) and the connection stays open.

- **Source:** JSON-RPC 2.0 §4, §6; old docs `docs/protocol.md` §1 (one message per line, batches taken); Q-PROTO-7.
- **Acceptance:**
  - `fs_proto_18_batch_is_answered_in_order`: *Given* a batch of `flow.status`, an unknown method and `inbox.list`, *when* it is sent, *then* the answer is an array of three in that order, the second an error with code −32601.
  - `fs_proto_18_notification_gets_no_answer`: *Given* `inbox.list` sent with no `id`, *when* it is handled, *then* nothing is answered.

#### FS-PROTO-19 Every method takes the flow it is scoped to

Every method that is not a `flow.*` method takes an optional `flow` parameter (and the CLI `--flow <id>`), which runs it on the worktree where that flow lives ([08-flows.md](08-flows.md) FS-FLOW-62); `flow.*` methods resolve the worktree from the flow's ID. Results, events and file versions of a scoped call name paths relative to that worktree, and its events carry `flow`.

- **Source:** [08-flows.md](08-flows.md) FS-FLOW-62 (Q-FLOW-7, plan Q12); old docs `docs/protocol.md` §11 (the reserved `change` parameter).
- **Acceptance:**
  - `fs_proto_19_every_method_takes_flow`: *Given* the method table, *when* each method's parameters are listed, *then* every method outside `flow.*` and `rpc.*` takes an optional `flow`.

#### FS-PROTO-20 `rpc.hello` comes first and agrees the version

The first call on every connection is `rpc.hello {protocol, client: {name, version}, events?, table?}`. Any other call before it is refused (`rpc/no-hello`, exit 2). The protocol version is `MAJOR.MINOR.PATCH` and starts at 1.0.0 with this engine: the server accepts a client whose major equals its own and whose minor is at most its own, and refuses others (`rpc/version`, exit 2, naming the version it speaks). A minor version adds methods, events, optional parameters or result members; a major version removes or changes them; a client ignores members it does not know. The result holds: the protocol version; the engine's version and the commit it was built from; the project's root; the epoch and the last seq sent; the hash of the method table, and `sameTable` when the client gave `table`; the project's signing mode; the event types this connection will receive (`events` narrows them; none given means all).

- **Source:** plan §3.13 (`rpc.hello` first), §7.6 (the binary names its commit; `rpc.describe` as a check that both sides were built from one table); decision 0122 (versions); old docs `docs/protocol.md` §2.
- **Acceptance:**
  - `fs_proto_20_call_before_hello_is_refused`: *Given* a new connection, *when* `flow.status` is sent first, *then* it is an error with `rule: rpc/no-hello` and `exit: 2`.
  - `fs_proto_20_newer_minor_is_refused`: *Given* a server speaking 1.0.0, *when* a client says `1.1`, *then* `rpc.hello` is refused with `rpc/version` naming 1.0.0; *and when* it says `1.0`, *then* it is accepted.
  - `fs_proto_20_table_hash_is_checked`: *Given* a client built from another table, *when* it gives its table hash, *then* the result says `sameTable: false`.

#### FS-PROTO-21 `rpc.describe` gives the table as data

`rpc.describe` returns the method table: per method its name, kind and flags, parameters with their types and defaults, result type, exits and command form; the event types and their members; the error codes and the rules of FS-PROTO-12; and the table's hash, equal to `rpc.hello`'s.

- **Source:** plan §3.13, §7.6; old docs `docs/protocol.md` §2.
- **Acceptance:**
  - `fs_proto_21_describe_matches_the_table`: *Given* the server, *when* `rpc.describe` is called, *then* its methods equal FS-PROTO-02's table and its hash equals the one `rpc.hello` gave.

#### FS-PROTO-22 The server writes only when a call asks

The server changes nothing under the project, its worktrees or the settings folder except as a write call asks, and except its own files (FS-PROTO-14). It runs no write on a timer: it never runs `inbox.notify`, `gc`, a gate or a step by itself. Its periodic check (FS-PROTO-24) only reads and sends events.

- **Source:** principle FS-PRIN-13; Q-PROTO-9; old docs `docs/protocol.md` §5 (the periodic check sent events).
- **Acceptance:**
  - `fs_proto_22_idle_server_writes_nothing`: *Given* a server on Lend with a question open for ten days at its standing clock and a notify command set, *when* it runs idle through ten watch periods, *then* the project and the settings folder are byte-identical and the notify command never ran.

#### FS-PROTO-23 The server's process options are the CLI's

A server started with `--now`, `SHERPA_SEED`, `SHERPA_RECORDING`, `SHERPA_TOOLS`, `SHERPA_HOME` or `--allow-env` applies them to every call it runs, with the same refusals as the CLI ([01-records.md](01-records.md) FS-REC-21, FS-REC-22; [13-targets-release.md](13-targets-release.md) FS-REL-05). A call cannot change them.

> **Note 2026-12-18 (M9, part 3): how far E04 runs through a server process.** `fs_proto_23_standing_clock_applies_to_calls` runs E04 through `sherpa serve --stdio --now 2026-12-24T10:00:00.000Z` on Lend after E01 (engine-built), with `SHERPA_RECORDING` holding E04's scenario writer: `flow.start`, the intent step (the recorded scenario writer), `flow.confirm`, and the first G2 step, refused with `model/unrecorded` because the recording holds no judge. The rest of E04 through a process (judges, G3, code writers, Xcode and Gradle) needs M10's recordings. "Every time written" is every instant in a file those calls changed that is neither in the recorded answer nor already in the project (those are the scenarios' data, carried into the IR and its views); each is the standing instant.

- **Source:** plan §3.13 (`--now`, `SHERPA_SEED`, `SHERPA_RECORDING`, `SHERPA_TOOLS` for tests); [13-targets-release.md](13-targets-release.md) FS-REL-05 ("a server started with it").
- **Acceptance:**
  - `fs_proto_23_standing_clock_applies_to_calls`: *Given* a server started with `--now 2026-12-24T10:00:00.000Z` and a recorded provider, *when* E04 runs through it, *then* every time written is that instant.

#### FS-PROTO-24 Changes made outside are noticed

The server notices changes under the project made by another process (a CLI, an editor, git) within its watch period (2 seconds unless `serve --watch <seconds>` says otherwise), and sends `workspace` with each changed path, its new version (none when it went away) and `by: outside`, then the `flow` and `inbox` events those changes imply. It watches the whole project, `generated/` and `native/` included, except `.git/`, `.sherpa/cache/`, `.sherpa/runs/`, `.sherpa/run/`, `.sherpa/apply/` and temporary files.

- **Source:** plan §7.6 (`workspace` including `generated/` and `native/`); old docs `docs/protocol.md` §3 ("what changed", `by: outside`).
- **Acceptance:**
  - `fs_proto_24_cli_change_is_seen`: *Given* a server with a watch period of 1 second and a client subscribed, *when* the CLI answers a question of E04's flow, *then* within 2 seconds the client receives `workspace` naming the flow record with `by: outside`, then `flow` for that flow.

### Events

#### FS-PROTO-25 Events: one notification, numbered without gaps

Every event is a JSON-RPC notification of method `event` whose params hold `type`, `seq`, `epoch` and the type's members. `seq` starts at 1 when the server starts and grows by exactly one per event the server emits, across all connections; a connection that receives fewer types (FS-PROTO-20) sees gaps only for the types it narrowed away. The types:

| Type | Sent when | Members |
|---|---|---|
| `flow` | a flow's status changed (after a write, or a change noticed outside) | `flow`, `title`, `kind`, `entry`, `state`, `phase`, `step`, `waiting` (the act and subject, or none), `worktree?` |
| `stage` | a write call started, finished, failed or was cancelled | `call`, `method`, `phase` (`started`, `finished`, `failed`, `cancelled`), `exit?`, `flow?`, `request?` (to its own connection) |
| `progress` | a long write appended to the run log, or started a part of a step | `call`, `method`, `flow?`, `step`, `done?`, `of?`, the meter's figures ([11-models.md](11-models.md) FS-MODEL-38) |
| `finding` | a gate raised, changed or closed a finding | `gate`, `subject`, `id`, `key`, `severity`, `status` |
| `approval` | a green light or a release approval was recorded | `kind` (`green-light`, `release`), `id`, `flow?`, `artifact?`, `by` |
| `waiting` | a call ended with exit 3 | `call`, `method`, `flow?`, `act`, `subject`, `questions` (IDs) |
| `workspace` | files under the project changed | `changed: [{path, version}]`, `by` (a call ID or `outside`) |
| `inbox` | a question of the inbox was born or closed | `born: [{id, flow?, subject, source}]`, `closed: [ids]` |
| `release` | a `target.*`, `release.*` or `gate.*` call on G5 changed a setting or the release record; or the periodic check finds a warning of [13-targets-release.md](13-targets-release.md) FS-REL-44 not reported in this epoch | after a call: `call`, `method`, `target?`, `app?`, `exit`; from the check: `warnings` |
| `log` | an entry was appended to a run log | `entry` |

- **Source:** plan §3.13 (events an enum with `seq` from the start, S6-05), §7.6; old docs `docs/protocol.md` §9.
- **Acceptance:**
  - `fs_proto_25_seq_grows_by_one`: *Given* a client subscribed to every type, *when* E04 runs through the server, *then* the seqs it receives are 1, 2, 3, … with no gap and no repeat, all with the same epoch.

#### FS-PROTO-26 What each write sends, in order

For a write call, the server sends: `stage` started; while it runs, `progress` and `log` as the run log grows, `finding` and `approval` as they are recorded; when it ends, `workspace` with every path it changed, then `flow` for each flow whose status changed, `inbox` when questions were born or closed, `waiting` when it ended with exit 3, `release` when FS-PROTO-25 says, and `stage` finished, failed or cancelled with its exit; then the call's answer. A read sends no event. No event carries a secret's value, a settings value of the machine, or text of a model's answer beyond findings' evidence.

> **Note 2026-12-18 (M9, part 3):** the reviewed snapshot of `fs_proto_26_e04_event_sequence` is `crates/sherpa-cli/tests/snapshots/e04_events.json`; besides seqs and times, each event's `epoch` is removed (it is drawn at start). It is rewritten with `SHERPA_BLESS=1` and reviewed in the diff.

- **Source:** plan §3.13; old docs `docs/protocol.md` §9–10 (order of `stage`, `progress`, `waiting`, `workspace`); principle FS-PRIN-16.
- **Acceptance:**
  - `fs_proto_26_e04_event_sequence`: *Given* E04 driven over the server by a scripted client, *when* its events are recorded with seqs and times removed, *then* they equal the reviewed snapshot.
  - `fs_proto_26_read_sends_nothing`: *Given* a subscribed client, *when* every read method runs, *then* no event is sent.

> **Note 2026-12-18 (M9, part 3):** while a write runs, the server reads the run log the host's calls append to (the process's `.sherpa/runs/R-<pid>.jsonl`) from where it ended when the call started, and reads it once more after the call returns, so no entry is missed. Each entry appended is one `log {entry}` and one `progress {call, method, flow?, step, done, calls, inputTokens, outputTokens, costUsd}`: `step` is the flow's next step as last seen (the method's name for a call not on a flow), `done` the entries appended so far, the figures FS-MODEL-38's (uncached calls only, cached ones count zero); `of` is not sent, because no step knows its total in advance. A `finding` event is sent for each findings record entry (keyed by its record ID) that is new or whose key, severity or state changed, and with `status: closed` for one gone from its record; findings and approvals are read from the records the call wrote, after it returns and before `workspace`. A call on a flow in a worktree (08 FS-FLOW-62) sends the worktree's `workspace` changes with `flow` and paths relative to the worktree, and the main tree's own changes (its stub) as for any call.

> **Note 2026-12-18 (M10): findings sent as they are raised.** While a write runs, the server reads the findings and approval records of the call's tree every 25 ms, and once more after the call returns, and sends a `finding` (or approval) event as soon as it is recorded, keeping the order and seq rules; the events after the call leave out what was already sent. This replaces the part of the M9 note above that sends findings and approvals after the call returns.

#### FS-PROTO-27 `rpc.since` replays after a dropped connection

The server keeps its last 10 000 events in memory. `rpc.since {epoch, seq}` answers `{gap: false}` and sends, on that connection and in order, every kept event after `seq`, then the live ones, with none lost or repeated between the two. When `epoch` is not the server's, or `seq` is older than the oldest kept event, it answers `{gap: true, epoch, seq}` (the server's epoch and its last seq) and sends only live events; the client then reads `workspace.state` again. Events are never written to disk; a restarted server starts a new epoch.

> **Note 2026-12-18 (M9, part 3):** "read `workspace.state` at seq S" is read as: S is the last seq the client had seen when it read (its hello's seq or its last event's); "three steps" are three writes as the flow asks (a step, or the act its wait asks for). The test named `fs_proto_27_dropped_connection_misses_nothing` runs on E04 (`crates/sherpa-cli/tests/acceptance.rs`); the earlier server test over `diagram.layout` writes is kept as `fs_proto_27_dropped_connection_misses_nothing_across_layout_writes`.

- **Source:** plan §3.13 (`rpc.since {seq}` replays after a reconnect), §5 (M9 acceptance: "`rpc.since` after a dropped connection"); S6-05; Q-PROTO-6.
- **Acceptance:**
  - `fs_proto_27_dropped_connection_misses_nothing`: *Given* a client that read `workspace.state` at seq S during E04, *when* its connection is dropped for three steps of E04 and it reconnects with `rpc.since {epoch, seq: S}`, *then* the events it receives from S + 1 on equal, in order, those a client connected throughout received.
  - `fs_proto_27_too_old_says_gap`: *Given* a server that has sent 10 050 events, *when* `rpc.since {seq: 1}` is called, *then* it answers `gap: true` with the last seq and replays nothing.
  - `fs_proto_27_other_epoch_says_gap`: *Given* a server restarted after the client's last event, *when* the client calls `rpc.since` with the old epoch, *then* it answers `gap: true` with the new epoch.

#### FS-PROTO-28 A slow subscriber: progress and log are merged, nothing else is dropped

When more than 256 events wait to be written to one connection, the server merges for that connection: consecutive `progress` events of the same call into the latest one, and `log` events into one `log` carrying the count of entries merged and the last entry. No other type is merged or dropped. When more than 10 000 events wait for one connection, the server closes it; the client reconnects with `rpc.since`. Merging never changes another connection's events or the seqs kept for replay.

- **Source:** plan §3.13 ("`log` and `progress` are coalesced past a per-subscriber threshold"); S6-05 (back-pressure).
- **Acceptance:**
  - `fs_proto_28_slow_reader_gets_merged_progress`: *Given* a client that reads nothing while a step writes 1000 run-log entries, *when* it then reads its events, *then* every `flow`, `stage`, `workspace` and `waiting` event is present in order, and `progress` and `log` are merged with the counts summing to 1000.
  - `fs_proto_28_stalled_reader_is_closed_and_replays`: *Given* a client that reads nothing while 10 001 non-mergeable events wait, *when* the server closes it and it reconnects with `rpc.since`, *then* it receives every kept event after its last seq.

#### FS-PROTO-29 No message carries a secret or key material

Before any message (an answer, an error, an event) is written to a connection or to standard output, it is checked against the secrets known in the process ([13-targets-release.md](13-targets-release.md) FS-REL-13) and for key material (FS-PROTO-04). A message that holds one is not sent; the call is answered instead with `rpc/secret` (exit 5) naming the method, and an event that holds one is replaced by a `log` entry saying an event was withheld.

- **Source:** principle FS-PRIN-16; old docs `docs/protocol.md` §7 (a last guard: a message with a private key's armour is not sent).
- **Acceptance:**
  - `fs_proto_29_secret_in_an_answer_is_withheld`: *Given* E10's keystore password registered as a known secret, and a recorded tool output that echoes it into a check's message, *when* `target.check` is called over the server, *then* no message on the connection holds the value and the call is answered with `rpc/secret`.

### The command line

#### FS-PROTO-30 Commands mirror methods

The command of method `<group>.<verb>` is `sherpa <group> <verb>`, the verb in lower case with a hyphen before each capital (`flow.greenLight` → `sherpa flow green-light`, `generate.coldProof` → `sherpa generate cold-proof`); the command of a one-word method `<name>` is `sherpa <name>` (`sherpa gc`, `sherpa drift`). A method declares which of its parameters are operands, in order (a flow's ID first for every `flow.*` method that takes one); every parameter is also an option `--<name in kebab case> <value>`. A boolean is a flag; a list is the option repeated or one comma-separated value; an object or a list of objects is one JSON value. A parameter given twice, an unknown option, a missing operand or a value of the wrong type exits 2 with the command's usage on standard error. There is no other spelling of a command.

- **Source:** plan §3.13 ("every method has a command"); principle FS-PRIN-18; Q-PROTO-8.
- **Acceptance:**
  - `fs_proto_30_every_method_has_its_command`: *Given* the method table, *when* each method but the four `rpc.*` is called on the CLI with `--help`, *then* it exits 0 and its usage names the method.
  - `fs_proto_30_options_map_to_parameters`: *Given* E01's proposals packet, *when* `sherpa flow accept <id> --packet <hash> --named P-1,P-2 --named P-3 --named P-4` runs, *then* the accept recorded is the one `flow.accept {id, packet, named: [P-1, P-2, P-3, P-4]}` records over the server.
  - `fs_proto_30_unknown_option_is_usage`: *Given* the CLI, *when* `sherpa flow status <id> --verbose` runs, *then* it exits 2 and prints the usage of `flow status` on standard error.

#### FS-PROTO-31 Global options, the environment, and the one CLI-only option

Every command takes: `--root <folder>` (default: the nearest folder upwards from the current one that holds `.sherpa/`; none found is `project/none`, exit 2, except for `init`), `--json`, `--now <time>`, `--flow <id>`, `--allow-env` and `--help`. The environment variables the engine reads are `SHERPA_HOME`, `SHERPA_NOW`, `SHERPA_SEED`, `SHERPA_RECORDING`, `SHERPA_TOOLS`, `SHERPA_IDENTITY_OVERRIDE` and `SHERPA_TRUSTED_ROOTS`, each defined where its rule is. The only option with no method parameter is `target secret --prompt`, which reads a secret from a terminal ([13-targets-release.md](13-targets-release.md) FS-REL-12) and has no equivalent over the server.

- **Source:** plan §3.13; [01-records.md](01-records.md) FS-REC-21, FS-REC-22; [13-targets-release.md](13-targets-release.md) FS-REL-05, FS-REL-12, FS-REL-21.
- **Acceptance:**
  - `fs_proto_31_root_is_found_upwards`: *Given* the CLI run in `generated/ios/` of Lend, *when* `sherpa workspace state` runs, *then* it reads Lend.
  - `fs_proto_31_no_project_is_usage`: *Given* a folder with no project above it, *when* `sherpa flow status CH-<uuid>` runs, *then* it exits 2 with `project/none`.

#### FS-PROTO-32 Usage, help and version

`sherpa --help` lists the groups and one-word commands; `sherpa <group> --help` lists the group's commands; `sherpa <command> --help` shows the command's operands, options, exits and whether it reads or writes. All of it is generated from the table. `sherpa --version` prints the engine's version and the commit it was built from, the same as `rpc.hello`.

- **Source:** plan §3.13 (usage text from the table), §7.6 (`sherpa --version` names the commit).
- **Acceptance:**
  - `fs_proto_32_usage_snapshot`: *Given* the table, *when* every help text is rendered, *then* it equals the reviewed snapshot.
  - `fs_proto_32_version_names_the_commit`: *Given* the binary, *when* `sherpa --version` runs and `rpc.hello` is called, *then* both name the same version and commit.

#### FS-PROTO-33 The command line needs no server

A command runs the engine in its own process on the project: it neither needs nor uses a running server, and takes the writer lock for a write like any process (FS-PROTO-07). A server running on the same project notices its changes (FS-PROTO-24).

- **Source:** [01-records.md](01-records.md) FS-REC-16 ("so a CLI can write between two calls"); principle FS-PRIN-18.
- **Acceptance:**
  - `fs_proto_33_cli_works_beside_a_server`: *Given* a running server on Lend between two calls, *when* the CLI runs E04 to `done`, *then* it exits 0 and the server's next `flow.status` on that flow reports `done`.

### Reads the other files leave to this one

#### FS-PROTO-34 `workspace.state` is the whole picture at open, with its seq

`workspace.state {flow?}` returns, read together: the project's root; the server's epoch and the seq of the last event sent before the read (absent on the CLI); a pending apply, if any; every brief with its name, version and confirmed hash; every IR file with its ID, kind, status, version, file version and the flow that holds it; every flow open, parked or living in a worktree, with its kind, entry, state, phase and `waiting` ([08-flows.md](08-flows.md) FS-FLOW-67); the number of open questions in the inbox; the targets with their pack versions; and, per subject, each gate's last status. A client that reads it and then calls `rpc.since` with its seq misses no change.

- **Source:** plan §7.6 (`workspace.state` at open); [08-flows.md](08-flows.md) FS-FLOW-67; S6-05 (`seq`).
- **Acceptance:**
  - `fs_proto_34_state_then_since_misses_nothing`: *Given* E04 running over the server, *when* a second client reads `workspace.state` at a random point and subscribes with `rpc.since` from its seq, *then* its state updated by the events it receives equals `workspace.state` read at the end.

#### FS-PROTO-35 `check` is the project's whole check

`check` is a long read that runs, on the project as it is: the IR check ([02-ir.md](02-ir.md) FS-IR-83) with the brief, decisions, team rules, packs and configuration it reads; the brief checks ([05-interview-brief.md](05-interview-brief.md) FS-BRIEF-08); the records' checks ([01-records.md](01-records.md) FS-REC-01, FS-REC-04, FS-REC-07); the settings' scopes ([13-targets-release.md](13-targets-release.md) FS-REL-06); the packs' ([10-packs.md](10-packs.md) FS-PACK-03); and the Markdown views' ([15-diagrams.md](15-diagrams.md)). It returns the diagnostics sorted by file, position and rule, and exits 1 when any is an error. `ir.check {id?}` runs the IR part only.

> **Note 2026-12-18 (M9):** `check` runs the IR check, the views' check, the records' checks (`record/unknown` for a file outside the map, `record/not-canonical` for a committed YAML record outside `ir/` whose bytes differ from its data written by the canonical writer, keys in the order read) and, when the host has installed packs, the settings' scopes. The brief checks and the packs' own diagnostics are not run by `check` yet.

- **Source:** [01-records.md](01-records.md) (`check` reports `record/unknown`, `record/not-canonical`, `settings/duplicate`); M2 report ("M9: `ir check` reads its whole context").
- **Acceptance:**
  - `fs_proto_35_check_reports_every_area`: *Given* Lend with one unknown file under `.sherpa/`, one re-indented finding record and one simulator name in `config.yaml`, *when* `check` runs, *then* it reports `record/unknown`, `record/not-canonical` and `settings/out-of-scope`, exits 1, and writes nothing.

#### FS-PROTO-36 Reading files, briefs, flows and packets

- `ir.read {id, version?, view?, flow?}` returns the IR file's text (`view: yaml`, the default) or its Markdown view (`markdown`, [04-semantics.md](04-semantics.md) FS-SEM-45), its status, version and file version; `version` names a frozen version and reads its frozen copy.
- `brief.read {brief, flow?}` returns the brief's text and file version, and its chain: each link's number, kind, flow, file version and whether it is closed.
- `flow.show {id}` returns the flow record as data and the list of its packets by hash.
- `release.packetText {app, packet}` returns the exact text of a G5 packet kept by hash ([13-targets-release.md](13-targets-release.md) FS-REL-41), as `flow.packetText` does for a flow's.
- `file.read {path, flow?}` returns a file of the project: text as text, any other bytes in base64, with its version. It refuses `.git/`, `.sherpa/cache/`, `.sherpa/run/`, the settings folder and anything outside the root (`file/forbidden`, exit 2), and a file over 8 MiB (`file/too-large`, exit 2).
- `file.provenance {path}` returns, for a file under `generated/<target>/`, its lock entry: the unit, writer, IR, version, element, key and state ([09-generation.md](09-generation.md) FS-GEN-16), or `unknown`.
- `file.engine {path}` returns the bytes the engine would write for that file without a model (as `drift.restore` would), or `unknown` when only a model could write them.

> **Note 2026-12-18 (M9, part 3): `file.provenance`.** The lock entry is returned with two members added: `element`, the unit ID's third part when it has one, and `state`, the unit's state against the target's plan (09 FS-GEN-16), when the host can plan. In `fs_proto_36_provenance_of_a_generated_file` the engine's test pack writes no SwiftUI view, so the loan list screen's model unit (`Sources/LendLoans/LoanListModel.swift`) stands for "the iOS loan list view".

- **Source:** plan §7.6 (`ir.read {version?, view?}`, `brief.read`, `flow.show`, `file.provenance`, `file.engine`); old docs `docs/protocol.md` §6 (`file.read`: not `.git/`, not the cache, not outside the root, size limit, base64); Q-PROTO-11.
- **Acceptance:**
  - `fs_proto_36_frozen_version_is_read`: *Given* Lend after E04, *when* `ir.read {id: lend.loans, version: 0.1.0, view: markdown}` runs, *then* it returns the Markdown view of the frozen 0.1.0 copy.
  - `fs_proto_36_cache_is_forbidden`: *Given* Lend, *when* `file.read {path: .sherpa/cache/calls/x}` runs, *then* it exits 2 with `file/forbidden`.
  - `fs_proto_36_provenance_of_a_generated_file`: *Given* Lend after E01, *when* `file.provenance` is read for the iOS loan list view, *then* it names its unit, writer, `lend.loans`, version 0.1.0 and state `current`.

#### FS-PROTO-37 `trace.matrix` and `verdict.read`

`trace.matrix {brief?}` is a read returning [02-ir.md](02-ir.md) FS-IR-85's matrix, with, per element, the scenarios that cover it ([04-semantics.md](04-semantics.md)) and, per target, the units and tests generated from it ([09-generation.md](09-generation.md)), sorted as FS-IR-85 says. `verdict.read {gate, subject}` returns the verdict records of a gate on a subject ([07-gates.md](07-gates.md) FS-GATE-20) as data, newest first.

> **Note 2026-12-18 (M9):** `trace.matrix` returns, per brief, FS-IR-85's matrix and `units`: per IR file and per target with a lock, the units its lock generated from that file (a lock entry names its IR file, not an element). The scenario column waits for 04's definition of which scenario covers which element; it is not built yet.

- **Source:** [02-ir.md](02-ir.md) FS-IR-85 ("the method is in 14-protocol.md"); S5-04; plan §7.6 (`trace.matrix`, `verdict.read`).
- **Acceptance:**
  - `fs_proto_37_matrix_reaches_units`: *Given* Lend after E01, *when* `trace.matrix` is read, *then* R-2 lists `lendThing`, the scenarios covering it and, for each target, the units generated from it.
  - `fs_proto_37_verdicts_are_read`: *Given* Lend after E01, *when* `verdict.read {gate: G2, subject: lend.loans}` runs, *then* it returns the record holding the judge question's samples, and nothing is written.

#### FS-PROTO-38 `brief.answer` closes a brief's open question outside a flow

`brief.answer {brief, question, answer}` is an act that answers an open question `Q-n` of a brief when no open flow holds that brief: the question a gate asked as `question/overdue:<Q-n>` ([07-gates.md](07-gates.md) FS-GATE-02), typically at G5. It appends one decision to the brief's decision log closing the question ([05-interview-brief.md](05-interview-brief.md) FS-BRIEF-44, `source: gate`), with the person's words, author and act; it follows FS-BRIEF-07 for a high-risk question (`question/high-risk-proposed`, exit 5); it changes no brief entry. A brief held by an open flow is refused (`brief/busy`, exit 5): the flow's `flow.answer` answers it. An unknown or closed question is refused (`question/closed`, exit 5).

> **Note 2026-12-18 (M9):** a brief is held while a flow on it is not `done` or `closed` (open, parked or elsewhere). "Its proposed answer" for a high-risk question is the proposed text given as the answer (compared trimmed, case ignored). The same words by the same person given again change nothing (`repeated: true`).

- **Source:** [07-gates.md](07-gates.md) FS-GATE-02 (G5 asks Q-1; its answer is the decision that closes it); [05-interview-brief.md](05-interview-brief.md) FS-BRIEF-44 (`fs_brief_44_closing_q1_appends_a_decision`: "E10 closing Q-1"); M7 report (answering Q-1 by an act was left open); old docs `docs/protocol.md` (`question.close`); Q-PROTO-10.
- **Acceptance:**
  - `fs_proto_38_q1_closed_before_g5`: *Given* Lend after E01 with Q-1 open, *when* `brief.answer {brief: lend, question: Q-1, answer: "Kept on the phone, never shown in the app."}` is given, *then* the decision log gains one entry closing Q-1 and the next G5 run raises no `question/overdue:Q-1`.
  - `fs_proto_38_held_brief_is_refused`: *Given* E03 open on Lend's brief, *when* `brief.answer` is given on Q-1, *then* it exits 5 with `brief/busy` naming E03's flow.

### Retention and repair

#### FS-PROTO-39 `gc` on the wire, and its limits by name

`gc.plan` and `gc` are [01-records.md](01-records.md) FS-REC-19 and FS-REC-20 as methods. Their limits are the person's settings `gc.cacheDays` (default 30), `gc.cacheSize` (default 2 GB, a byte count or a number with `KB`, `MB` or `GB`, powers of 1000) and `gc.runLogDays` (default 90), read from the settings folder; any of them in a project file is `settings/out-of-scope`. `gc` is a write under the lock; it never removes `.sherpa/run/` while its server lives, nor a staging copy or cache entry of a flow that is not `done` or `closed`. `gc.plan` lists what `gc` would remove; `gc` returns what it removed and the bytes freed.

> **Note 2026-12-18 (M9, part 3):** a `gc` key in `.sherpa/config.yaml` or `.sherpa/settings.yaml` is `settings/out-of-scope` (error, pointer `/gc`), reported by `check` and in `gc.plan`'s `diagnostics`, and never read: the limits stay the settings folder's. `fs_proto_39_plan_equals_what_gc_removes` runs on Lend after E01 then E04, and the end-to-end tests (`crates/sherpa-cli/tests/e2e_scenarios.rs`) run the same check on every scenario's own end state (E01–E09, E14), with the host's clock 100 days after the machine's; `gc` removes exactly the paths `gc.plan` listed, in its order, and no other file changes.

- **Source:** [01-records.md](01-records.md) FS-REC-19, FS-REC-20, Q-REC-4 (limits are machine settings); OD-19 (30 days, 2 GB, 90 days); S6-04; Q-PROTO-12.
- **Acceptance:**
  - `fs_proto_39_limits_come_from_the_settings_folder`: *Given* `gc.cacheDays: 7` in the settings folder and cache entries 10 days old of a `done` flow, *when* `gc.plan` runs, *then* it lists them under the limit `gc.cacheDays`.
  - `fs_proto_39_project_limit_is_out_of_scope`: *Given* `gc.cacheDays` in `.sherpa/config.yaml`, *when* the project is loaded, *then* it reports `settings/out-of-scope`.
  - `fs_proto_39_plan_equals_what_gc_removes`: *Given* Lend after E01 to E09 with a standing clock moved 100 days, *when* `gc.plan` and then `gc` run, *then* `gc` removes exactly the paths `gc.plan` listed.

#### FS-PROTO-40 `records.normalize` rewrites layout only

`records.normalize {paths?}` is a write that rewrites in canonical form ([01-records.md](01-records.md) FS-REC-05, FS-REC-08) each committed record whose data is valid and whose bytes are not canonical (`record/not-canonical`), and each Markdown view record that is stale or orphaned ([15-diagrams.md](15-diagrams.md) FS-UML-28, rewritten from its IR file or removed), and returns each path it rewrote or removed. It never changes a record's data, never touches an IR draft (`ir/hand-edited` stays a check's finding, [06-ir-writing.md](06-ir-writing.md)), a human file, or a record whose data is invalid (listed, left as it is, exit 1).

> **Note 2026-12-18 (M9):** nothing under `.sherpa/ir/` is normalized (drafts, current and frozen IR files alike); the canonical form is the canonical writer's output for the record's data with its keys in the order read. A record that does not read is listed under `invalid` and the call exits 1 (`record/invalid`).

- **Source:** [01-records.md](01-records.md) Q-REC-2 ("a `records normalize` write that changes only layout and logs what it changed; never a silent rewrite").
- **Acceptance:**
  - `fs_proto_40_reindented_record_is_normalized`: *Given* a finding record re-indented by hand, *when* `records.normalize` runs, *then* the file's bytes are canonical again, its data is unchanged, and it is the one path returned.
  - `fs_proto_40_draft_is_never_normalized`: *Given* a hand-edited IR draft, *when* `records.normalize` runs, *then* the draft keeps its bytes and `check` still reports `ir/hand-edited`.

### The generated reference

#### FS-PROTO-41 The reference is generated from the table and checked

The protocol reference (methods with parameters, results, exits, kinds and commands; events with their members; error codes and the rules of FS-PROTO-12; the CLI's usage) is generated from the method table into `docs/rewrite/protocol.md` (until M11 moves it to `docs/protocol.md`). The repository's check fails when the committed reference differs from what the table generates, and when a method of the table has no acceptance test that calls it over the server.

- **Source:** plan §3.13 (`docs/protocol.md` from the table), §4.6 (`xtask protocol --check`); old docs `docs/protocol.md` (generated sections checked by a test); Q-PROTO-13.
- **Acceptance:**
  - `fs_proto_41_reference_matches_the_table`: *Given* the committed reference, *when* it is generated again from the table, *then* the two are byte-identical.

### Both fronts, end to end

#### FS-PROTO-42 Every end-to-end scenario passes over JSON-RPC too

Each end-to-end scenario of [16-reference-app.md](16-reference-app.md) runs twice from equal copies with the same clock and seed: once driven through the CLI, once through one connection to the server. The two runs end with byte-identical projects (machine files aside), the same exits at every call, and, for the server run, an event stream that FS-PROTO-25 to FS-PROTO-28 accept.

- **Source:** plan §4.4 ("each through the CLI and again through JSON-RPC"), §5 (M9 acceptance: "every e2e scenario also passes over JSON-RPC"); principle FS-PRIN-18.
- **Acceptance:**
  - `fs_proto_42_e01_over_the_server_equals_the_cli`: *Given* two equal copies of an empty Lend project with the script and recordings, *when* E01 runs through the CLI on one and through the server on the other, *then* the two projects are byte-identical at the end and every call had the same exit.

## Deliberate differences

- **The server is local only.** No WebSocket, no TCP port, no token, origin or loopback checks; a Unix socket with owner-only permissions and a peer-credential check, or standard input and output. Reason: decision 0210; a network-reachable server would be a new decision. The old `-32004` (a signing call from another machine) has no case left.
- **Error codes follow the exit** (−32000 minus the exit), and a wait (exit 3) is an error carrying the status in `data.result`. The old engine used `-32000` for every engine error and answered some waits as results with `needs-human`. Reason: FS-PRIN-18's acceptance ("`data.exit` (or 0 for a result)"); one rule for clients.
- **Events are numbered** (`seq`, `epoch`) and replayed with `rpc.since`; a `flow` event exists. The old engine had no seq, no replay and no `flow` event (the IDE re-read `flow.status`). Reason: S6-05, plan §3.13.
- **Progress and log events are merged for a slow subscriber;** nothing else is dropped. Reason: S6-05 (back-pressure).
- **The server never writes on a timer.** The old periodic check could act on due questions (delegation, parking) and the old `hand.notify`; now it only sends events, and `inbox.notify` runs on a call. Reason: FS-PRIN-07, FS-PRIN-13.
- **Reads answer from disk, crash-consistent,** not from an in-memory snapshot. Reason: the same guarantee as the CLI's, with nothing to keep in step (Q-PROTO-5).
- **A read never writes a cache,** including the IR check cache. Reason: FS-PRIN-13 (Q-PROTO-1).
- **One spelling per command,** derived from the method name; the old forms with flags (`flow create`, `flow spec`, `generate --plan`, `drift --restore`, `eval --check`, `finding uphold|dismiss`) are gone. Reason: plan §3.13 (the grammar comes from the table).
- **Retired methods** (each replaced or made unnecessary by a decided rule): `app.facts` (in `release.show` and G5's packet), `decision.add` and `question.close` (decisions are written by acts; `brief.answer` outside flows), `drift.check` (`drift`), `eval.blocked` (`eval.check`), `expect.check`, `expect.transcribe`, `finding.answer`, `finding.list` (`gate.results`), `flow.check`, `flow.count` (`flow.cost`), `flow.greenLightPacket`, `flow.open`, `flow.packet` (`flow.status` and `flow.packetText`), `flow.read`, `flow.resolve`, `flow.revise`, `flow.scenarios`, `flow.verify` ([08-flows.md](08-flows.md): no advanced steps), `gate.packet` (G5's packet is staged by `gate.run`), `generate.run` (`generate`), `hand.adopt`, `hand.cap`, `hand.decide`, `hand.declare`, `hand.notify` ([08-flows.md](08-flows.md) Q-FLOW-4), `inbox.reopen` (no expiry), `interview.run`, `ir.write`, `ir.revise`, `scenario.propose` (flows only), `ir.bump` (Q-PRIN-2), `ir.graph` (the diagram reads), `ir.link`, `ir.view` (the Markdown view record is written with its file, [15-diagrams.md](15-diagrams.md)), `metrics`, `policy.show`, `policy.showG3` (in the green-light packet), `release.propose`, `replay.run` (`replay`), `rpc.methods` (`rpc.describe`), `status` (`workspace.state`), `tools.ensure` (pack recipes), the `change.*` aliases.
- **New methods:** `rpc.since`, `brief.read`, `brief.answer`, `check`, `gc`, `gc.plan`, `records.normalize`, `init`, `trace.matrix`, `verdict.read`, `file.provenance`, `file.engine`, `release.packetText`, `pack.list`, `pack.check`, `eval.calibration`, `eval.stability`, the diagram and outline reads of [15-diagrams.md](15-diagrams.md). Reason: the rules they serve (each cited in FS-PROTO-02).
- **Protocol version restarts at 1.0.0.** Reason: decision 0206 (nothing to be compatible with).

## Open questions

All are **Decided 2026-12-18 (0210): the recommendation.** The owner reviews them before M11.

- **Q-PROTO-1 The check cache and "reads write nothing".** [02-ir.md](02-ir.md) FS-IR-83 lets the check write `.sherpa/cache/checks/`, while [FS-PRIN-13](00-principles.md) says a read changes no byte under the project, and `ir.check` is a read. **Recommendation:** reads never write the cache (they read it and compute the rest in memory, the server keeping its own memo); every write that checks the project refreshes it (FS-PROTO-05). FS-IR-83 gets a dated note: "writes nothing; the cache is refreshed by writes". **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-2 Where the socket lives.** [01-records.md](01-records.md)'s map has no path for a server. **Recommendation:** add a machine path `.sherpa/run/` (`server.sock`, `server.json`) to the map and to `.sherpa/.gitignore`; fall back to the user's runtime folder when the socket path is too long (FS-PROTO-14). 01 gets a dated note. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-3 Transports.** Plan §3.13 had stdio and WebSocket. **Recommendation:** stdio and a Unix socket only (FS-PROTO-13, FS-PROTO-16), per 0210's condition; the IDE starts `sherpa serve --stdio` as a child or connects to the socket. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-4 A wait over JSON-RPC.** Result or error? **Recommendation:** an error with `exit: 3` and the status in `data.result` (FS-PROTO-10), so the rule "result iff exit 0" has no exception and FS-PRIN-18's test holds as written. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-5 Reads during a write.** From an in-memory snapshot (plan §3.13), or from disk? **Recommendation:** from disk: atomic files, the apply journal and "record last" ordering already make every intermediate state one a read can report, the CLI behaves the same, and nothing must be kept in step (FS-PROTO-06). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-6 Event retention.** **Recommendation:** in memory, the last 10 000 events; `gap` past them or across a restart (FS-PROTO-27). Events are notifications, not records; the project's state is the truth. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-7 Batches.** **Recommendation:** accept them as JSON-RPC 2.0 says (FS-PROTO-18): a standard over a local choice. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-8 Short command forms.** [09-generation.md](09-generation.md) writes `drift --restore`, [12-eval.md](12-eval.md) `eval run --case`. **Recommendation:** no short forms and no verb flags; `drift.restore` is `sherpa drift restore`; 09's text is read as naming the method. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-9 Timed work in the server.** **Recommendation:** none; `inbox.notify` is called by a client (an IDE may call it when it opens), never by the server (FS-PROTO-22). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-10 Answering a brief's question outside a flow.** G5 asks Q-1 ([07-gates.md](07-gates.md) FS-GATE-02) but no method answers it outside a flow, and `flow.answer` needs a flow. **Recommendation:** a recorded answer `brief.answer` (FS-PROTO-38), not an approval, so FS-PRIN-08 keeps its two acts outside flows. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-11 Reading files through the engine.** A local client could read files itself. **Recommendation:** keep `file.read` (it resolves a worktree flow's tree and refuses machine paths), and add `file.provenance` and `file.engine` from plan §7.6 (FS-PROTO-36). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-12 Names of the `gc` limits.** **Recommendation:** `gc.cacheDays`, `gc.cacheSize`, `gc.runLogDays` in the settings folder (FS-PROTO-39). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-PROTO-13 Where the generated reference goes before M11.** `docs/protocol.md` still describes the old engine. **Recommendation:** generate into `docs/rewrite/protocol.md`; M11 replaces `docs/protocol.md` with it (FS-PROTO-41). **Decided 2026-12-18 (0210): the recommendation.**
