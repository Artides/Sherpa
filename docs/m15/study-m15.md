# M15 (server for the IDE): study before code

> **Superseded in part by 0170 (2026-12-13).** The user-facing Change of this study is gone: a person sees two flows, and the Change is the session record underneath them. The protocol is 1.1.0, with `flow.*` and `change.*` as deprecated aliases (0171). Build the IDE from [the IDE guide](../ide-guide.md).

2026-12-13 · stream `s/m15-server` of `docs/parallel.md`, from `integration` at cac69eb (M8's `change.*` wired) · plan `docs/review/3-piano-rivisto.md` §M15, §M13 (`rpc.cancel`, `progress`), §R6–R9, §5.2; D-12 · decisions read: 0033 (the server), 0046 and 0052 (signatures), 0053 (inbox), 0057 and 0075 (policy in shadow), 0060–0064 (M8), 0140 (M16's answers) · studies read: `docs/m8/study-m8.md`, `docs/m9/study-m9.md` (the form of this one), `docs/m16/study-m16.md` §3.3 and §3.6. Decisions of this stream: 0120–0129.

What this stream builds: the contract an IDE codes against, so that the IDE does everything from `sherpa serve`. A versioned protocol with a handshake; a method table that describes itself and from which `docs/protocol.md` is generated; cancellation and progress for long calls; versions of artifacts, so that a second client's stale write is refused; events for the workspace's changes and for what waits for a person; the reads an IDE's tree and editors need (`workspace.state`, `ir.read`, `file.read`, `ir.refs`); `ir.rename`; a signing flow in which no key material crosses the wire; the periodic check of `serve`. Not here: M16's `target.*`, `release.*` and `tools.ensure` (stream H, in parallel), whose names are reserved; M13's Change, which extends `change.*`; G3 by policy (question 5).

The owner is away and asked that work go on: each question of §3 is taken with its [Recommended] option and recorded in 0120 as taken by the integrator on the owner's standing instruction, to be reviewed.

[V] verified in the code; [P] proposed.

## 1. Where each part touches the code

### 1.1 The method table, and the document made from it

- [V] `METHODS` in `src/server/rpc.ts` maps a name to a handler, with `reads` and `artifact`; parameters are checked by hand in each handler (`text`, `optional`, `oneOf`), and an unknown parameter is ignored. `rpc.methods` lists names and four event types. A test reads the CLI's usage text and fails when a command has no method or a method has no command (0033).
- [P] Each entry gains what an IDE needs to call it without reading the code: a one-line `doc`, the `cli` line it mirrors, `params` (name, type, required, values, doc), a `result` sentence, `exit` (the CLI's exit code for a result), and flags: `reads`, `long` (calls models or tools: cancellable, reports progress), `signs` (takes `key`), `base` (the artifact whose version a write may name). Parameters are checked from the table before the handler runs; an unknown one is refused (question 8).
- [P] `rpc.describe` returns the table as data (for a client that generates its bindings). `docs/protocol.md` has hand-written sections (transport, handshake, errors, examples) and generated ones between markers (methods, events, reserved names); `scripts/protocol.ts` writes them, and `test/protocol.test.ts` fails when the document and the table disagree, as the README test does for commands.

### 1.2 Handshake and versions

- [V] There is no handshake and no version: a client cannot tell which server it talks to.
- [P] `PROTOCOL = "1.0.0"`. Every connection opened by a transport says `rpc.hello {protocol: "1.0"}` first; anything else before it is refused (`-32002`). The server takes a client whose major equals its own and whose minor is at most its own; otherwise `-32003`, with the version it speaks (question 1). The answer names the protocol, the engine, the project root, the methods, the events, the reserved names and what this server can do (`capabilities`). New methods, events and optional parameters are minor versions; a removed or changed one is a major version. An in-process caller of `RpcServer.handle` (tests, an embedding program) is trusted and need not say hello.

### 1.3 Authentication

- [V] The WebSocket side requires `?token=` (random unless given, compared in constant time), refuses a browser origin that is not this machine and listens on 127.0.0.1 (`serve.ts:128-140`). Stdio is the process's own pipe.
- [P] The token may also come as `Authorization: Bearer <token>` (a client that is not a browser keeps it out of URLs and logs). `serve --token-file <file>` writes the URL and token to a file only its owner reads (0600), for an IDE that starts the server and must not parse standard error. A connection from an address that is not loopback (`--host` given) cannot sign (§1.7).

### 1.4 Cancellation and progress

- [V] A call cannot be cancelled (0033, "Limits"). Model calls go through `ModelRunner.call` (`runner.ts:153`); tools through `Exec` (`generate/adapter.ts:17`), which a session may replace. Nothing in the core swallows a `RunStop` except `implement.ts:331` (iterations only) and the eval suite, which records each case's error and goes on (`eval/run.ts:415`).
- [P] `Session.signal` and `RunnerOptions.signal`, optional: the runner refuses a call when the signal is aborted, and stops waiting for a provider when it is aborted mid-call (`RunStop` code `cancelled`, a pause: what was asked is in the call cache, and the same call resumes). The server wraps the session's `Exec` so that a tool run stops (`SIGTERM`) when the call is cancelled. A call still waiting in the queue is taken out and never starts.
- [P] `rpc.cancel {id}` (a request of this connection) or `{call}` (any call, by the server's ID that every event carries). The cancelled request answers `-32800` with `data.cancelled`; its stage ends with phase `cancelled`. When a call ends after cancellation was asked, even if it returned (the eval suite goes on case by case), the answer is the cancellation: the client asked to stop and is told it stopped.
- [P] `progress` events during a long call, from the run log entries it writes: model calls so far, their cost, the last step (a call's label, a gate, a generation), with the call's ID. Program work between model calls (mutants, walks) is not cut short: the limit is written.

### 1.5 Concurrency between two clients

- [V] Calls that change the project run one at a time, in order (0033). Two clients can each act on what they read before the other's write.
- [P] **Versions.** `version` of an artifact is `sha256:` of its file: an IR's YAML, a brief, a change's record. `workspace.state`, `ir.read`, `file.read` and `change.show` give them. A write whose table entry has `base` takes an optional `base` parameter; when given, the server compares it with the live version *when the call's turn comes in the queue*, and refuses with `-32001`, `data: {artifact, base, live}` when they differ (question 4).
- [P] **Workspace events.** After every call that changes the project, and at each periodic check, the server compares the stamps of the files it watches (`.sherpa/` but the caches and the run logs) and sends `workspace {changed: [{path, version}], by}`: `by` is the call's ID, or `outside` for a change no call of this server made (a CLI in a terminal, an editor).

### 1.6 What an IDE reads

- [V] `status` gives briefs, IRs, targets and G4; `finding.list` one gate's findings; `gate.packet` and `change.packet` the packets; the views are files under `.sherpa/views/`. There is no way to read a file over the server.
- [P] `workspace.state`: one answer for the tree views: briefs (with G1 and open questions), IRs (kind, version, status, path, version of the file, frozen versions, G2), gates (the last run of each gate and artifact from the run log), findings (every findings file), approvals (every record), changes (every change), the inbox and code people write, and one `version` of the whole state. CLI `sherpa workspace`.
- [P] `ir.read {id, view: yaml|markdown}`: the text, the version, the path, the status, the frozen versions. `file.read {path}`: any file under the root but `.git/` and the caches, at most 4 MiB, a symbolic link that leaves the root refused; relative paths are of the root (question 7). CLI `sherpa ir read`, `sherpa file read`.
- [P] `ir.refs {id, element}`: where an element of an IR is named: its declaration, the references in its own file, in the files that require it (as `alias.Element` and in `uses`), and the prose that mentions it (titles, descriptions), each with its file, YAML path and line. CLI `sherpa ir refs`.

### 1.7 Signing over the server

- [V] Every signature is made by `ssh-keygen -Y sign -f <key>` on the machine that runs the engine (`signing.ts:33`); `key` is a path to a private key file or to the public key of a key `ssh-agent` holds; the settings may name it (`signingKey`). The engine never reads the key's bytes. Approvals are refused unless the signer is in the trusted approvers file with the right role (0046).
- [P] Over the server, `key` stays a path on the server's machine. A value that holds key material (a line break, `BEGIN`, `PRIVATE KEY`) is refused before anything runs, with a message that says why. A connection from an address that is not loopback cannot sign (`-32004`): the key would be the server's owner's, used by someone else. Every message the server sends passes a last guard: one that holds a private key's armour is not sent. The safe flow for an IDE is a key held by `ssh-agent` (with `ssh-add -c` the agent asks the person to confirm each signature): `key` is then the public key's path, and nothing secret is a file the server opens (question 2).

### 1.8 `ir.rename`

- [V] An IR draft is valid only as the end of its recorded chain of operations (0047): a rename must be an engine operation, recorded and replayable. Element IDs are `localId`s; references are `ref`s (`alias.ID`), `typeRef`s (`list<domain.Note>`), CEL expressions and `uses` lists.
- [P] `ir.rename {id, element, to}` on a top-level element of a draft (one of its `provides`, or an item of a top-level collection). Refused (`rename/*`): the file is frozen; `to` is not a `localId`; `to` is already a name anywhere in the file; a frozen file that requires this IR uses the element; the result fails a check of layer 1 that the files passed before. Otherwise every occurrence, as a whole word in a value that is not prose, in the file and in the drafts that require it, is replaced by `set` operations recorded with `by: rename` (an additive value of the operation's type), and the views are written again. Prose that names the element is reported, not changed.

### 1.9 Waits for a person, and the periodic check

- [V] `inbox.list` lists what waits for a person; a `Waiting` or `ChangeStopped` error, and a result whose status is `needs-human`, end a call that a person must continue (exit 3). M16 asks for the periodic check of signing deadlines in `serve`, with an event `release`.
- [P] `waiting` events when a call ends because a person must act: the method, the artifact, why, the questions. A periodic check in `serve` (`--watch <seconds>`, 30 by default, 0 for none): the workspace stamps (outside changes) and the inbox (new, due, delegated or parked entries, each told once), and a list of checks to which M16 adds the release deadlines; its event `release` is reserved now.

### 1.10 Exit codes

- [V] The CLI's exit codes: 0 done or passed, 1 failed, 2 usage, 3 waits for a person, 4 paused, 5 refused. Over the server nothing says them.
- [P] Each method's `exit` gives the CLI's code for its result; a finished stage carries it, and each error carries `data.exit` (§2 of the protocol document maps every error).

## 2. Conflicts with recorded decisions

| Decision | What it says | What M15 changes |
|---|---|---|
| 0033 server | Methods with named parameters, an unknown one ignored; no handshake; a long call cannot be cancelled; every client gets every event | A versioned handshake on every connection; parameters checked from the table, an unknown one refused; `rpc.cancel`; events carry the call's ID and, to the connection that made the call, its request ID; new events `progress`, `waiting`, `workspace`, `inbox` |
| 0033 transports | The token in the URL only | Also `Authorization: Bearer`; `--token-file`; a connection that is not loopback cannot sign |
| 0047 operations | `set` by link, asset-hash, bump, freeze, revise, scenario | Also `rename` |
| 0046/0052 signatures | The engine signs with a key file it names | Unchanged; over the server key material is refused, and a remote connection cannot sign |
| 0054 durations | A model call that runs past its role's time is refused | Also: a call is stopped when a person cancels it, as a pause |
| parallel.md | `rpc.ts`, `main.ts`, `README.md` are the integrator's | This stream is the server stream and edits them, as the task says |

## 3. Questions whose answers change the work

1. **Is the handshake mandatory?** [Recommended] Yes, on every connection a transport opens, stdio included: the IDE learns the version before anything else, and a mismatch is refused before a call runs. Alternative: optional, assumed 1.0 when absent. Changes: one check per message.
2. **How does a person sign through the IDE?** [Recommended] On the same machine, through the server, with `key` as a path (best: the public key of an agent-held key, confirmed per use); key material refused; no signing from a non-loopback connection. A detached flow (the server gives the bytes, the client signs, the server verifies) is left for a minor version: the bytes are made deep inside each use case, with times of their own, and two passes would not sign the same bytes. Changes: a new pair of methods and a pass through every signing use case.
3. **What does a cancelled call leave?** [Recommended] What it finished: a cancellation is a pause (exit 4), like a budget pause. Model calls answered are in the cache, and the same call resumes; files written before the stop stay, as they do after a pause today. Alternative: roll back to a snapshot; too costly, and nothing else in the engine does it.
4. **How are two clients kept apart?** [Recommended] One queue of writes, as now, and an optional `base` version on each write, checked at its turn; no locks and no leases. Alternative: a lease per artifact; more state, and a crashed IDE holds it.
5. **G3 by policy (D-12), activated with R6's counters.** [Recommended] Not in M15. R6's activation counts freezes in shadow with an audit packet, calibration packets and overrides: records that are the Result decision of M13's Change (R8), which does not exist yet. Today no class could be activated, and a switch with no counters behind it would be a switch nobody may turn. M15 keeps the verdicts readable (`policy.show`, `policy.showG3`) and the activation goes after M13. Changes: a milestone part moves.
6. **What may `ir.rename` rename?** [Recommended] A top-level element of a draft, with the refusals of §1.8, and a check of the result before anything is written. Alternative: every local ID (fields, states, nodes): the same names recur at every level (`draft` is a state, an enum value and a CEL string), so a rename by word would be wrong.
7. **What may `file.read` read?** [Recommended] Any file under the project root but `.git/` and `.sherpa/cache/`, at most 4 MiB, links that leave the root refused. Alternative: only `.sherpa/`; the IDE then cannot show generated code or `native/`.
8. **Unknown parameters.** [Recommended] Refused, with the method's parameters named: a typo is caught at once, and the handshake's minor version covers new ones.
9. **Exit codes over the server.** [Recommended] Every finished stage and every error carries `exit`, the code the CLI would give.
10. **The periodic check.** [Recommended] 30 seconds by default (`--watch`), the inbox and the workspace now, M16's release deadlines added by M16.

## 4. Stops

- A cancellation that cannot reach a model call (a provider that cannot be stopped): the server stops waiting and answers; the provider's process may finish on its own. Reported, not a stop.
- A rename that a check of the result refuses on the sample for a sound case: the rename is narrowed, not forced.

## 5. Measurements

None: nothing in M15 calls a model. Every test uses the stand-in.

## 6. Order of work

1. Tests first for the negative cases: an unauthenticated client is refused; a protocol version mismatch is refused; a cancelled run stops and says so; a second client's conflicting write is refused with the live version; no key material crosses the wire; a rename on a frozen file or with a collision is refused; an approval over the server without a valid signature is refused.
2. The core: the signal in the runner and the session, `ir.rename` and `ir.refs`, the reads (`workspace.state`, `ir.read`, `file.read`), versions.
3. The server: the table, the handshake, the connections, cancellation, progress, versions, events, the periodic check, the signing guards.
4. The CLI commands, the protocol document and its generator, the README.
5. The client script and the acceptance test: the change sequence of M8 over the server, and a cancelled call.
6. Decisions 0120–0126; the full suite once.
