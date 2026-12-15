# The protocol of `sherpa serve`

The reference an IDE codes against. Protocol **1.1.0**. Decisions 0033, 0120–0126 and 0170–0172; study `docs/m15/study-m15.md`.

The sections marked *generated* are written by `npx tsx scripts/protocol.ts` from the tables of `src/server/rpc.ts`. `test/protocol.test.ts` fails when they disagree with the tables. Everything else here is written by hand.

## 1. Transport

JSON-RPC 2.0, one message per line on stdio or one message per text frame on WebSocket. Batches are taken. A notification (a request with no `id`) gets no answer.

| | stdio | WebSocket |
| --- | --- | --- |
| Start | `sherpa serve --root <project>` | `sherpa serve --root <project> --port 0 --json --token-file <file>` |
| Address | the process's standard input and output | `ws://127.0.0.1:<port>/?token=<token>`, written to `<file>` (mode 0600) and to standard error as `{"url", "port", "token"}` |
| Who may connect | whoever started the process | a client that gives the token (`?token=`, or `Authorization: Bearer <token>`) from a page of this machine or no browser at all. A wrong or missing token gets HTTP 401, another site's origin HTTP 403 |
| May sign | yes | only from a loopback address (§7) |
| Ends | when the input ends and every call has been answered | on SIGINT or SIGTERM |

Options of `serve`: `--host <address>` (127.0.0.1 unless given), `--token <token>` (random unless given), `--watch <seconds>` (the periodic check, 30 by default, 0 for none).

**How an IDE connects.** Start `sherpa serve --root <project>` as a child process and speak over its pipes, or start it with `--port 0 --token-file <file>`, read the URL from the file and open a WebSocket. Then send `rpc.hello` and wait for its answer before anything else.

## 2. Handshake and versions

The first call of every connection is `rpc.hello`. Anything before it gets `-32002`.

```json
→ {"jsonrpc": "2.0", "id": 0, "method": "rpc.hello", "params": {"protocol": "1.1", "client": {"name": "my-ide", "version": "0.1.0"}}}
← {"jsonrpc": "2.0", "id": 0, "result": {"protocol": "1.1.0", "engine": {"name": "sherpa", "version": "0.0.0"}, "root": "/work/notes",
     "methods": ["approvals.ratify", "…"], "events": ["stage", "progress", "finding", "approval", "waiting", "workspace", "inbox", "release", "log"],
     "reserved": {"methods": {}, "events": {}, "params": {"change": "a later minor version"}},
     "capabilities": {"cancel": true, "progress": true, "versions": true, "signing": "none", "acts": "local", "watchSeconds": 30}}}
```

- The server takes a client whose **major** version equals its own and whose **minor** version is at most its own. Otherwise `-32003`, with `data.server`.
- A **minor** version adds methods, events, optional parameters or result fields. A **major** version removes or changes them. A client ignores result fields and event fields it does not know.
- `events` in `rpc.hello` limits the event types this connection receives. With no list it receives every type.
- `rpc.describe` returns the whole table as data: methods with their parameters, flags and exit codes, events, errors, and reserved names. A client can build its bindings from it.

## 3. Calls, the queue and concurrency

- A method that **reads** is answered at once, even while a write runs.
- A method that **writes** waits in one queue and runs after the call before it, in the order the calls came. A failed call does not stop the next one.
- **Parameters** are named, as the command names them. A missing or mistyped parameter, a value outside the allowed ones, or an unknown parameter gets `-32602`, with the parameter named. Relative paths in parameters of type `string (path)` are relative to the project's root.
- **Versions.** The version of an artifact is `sha256:` of its file: an IR's YAML, a brief, a change's record (`.sherpa/changes/CH-n.yaml`). `workspace.state`, `ir.read` and `file.read` give versions. A write that lists `base` among its parameters takes the version the client last read. When the call's turn comes in the queue, the server compares that version with the live one. If they differ, the call is refused with `-32001` and `data: {artifact, base, live}`, and nothing runs. This is how a second client's stale write is refused. Without `base` there is no check.
- **What changed.** After every write, and at each periodic check, the server compares the files it watches: `.sherpa/`, except its caches and run logs. It sends `workspace` with each changed path and its new version, and `by`: the call's ID, or `outside` for a change no call of this server made, such as a CLI in a terminal or another editor. Generated code under the target roots is not watched. Read it with `file.read`.

## 4. Cancellation and progress

- Every call gets a server ID, `c<n>`, which every event of the call names as `call`. To the connection that made the call, the events also carry `request`, its own request ID.
- `rpc.cancel {"id": <request id>}` cancels a call of this connection. `rpc.cancel {"call": "c7"}` cancels any call. The answer is `{call, state}`, where `state` is `queued`, `running` or `done`.
  - A **queued** call never starts. Its answer is `-32800` with `data.started: false`.
  - A **running** call stops at its next model call, at its next tool run (a tool already running gets SIGTERM), or as soon as a provider call under way is no longer waited for. Its answer is `-32800` with `data.started: true`, and its stage ends with phase `cancelled`.
  - A cancellation is a **pause** (exit 4). Model calls already answered stay in the call cache, and the same call, sent again, resumes from them. Files the call wrote before it stopped stay as they are, as after a pause for budget. Program work between two model calls (mutants, walks) is not cut short.
  - Four steps of a flow also stop between their parts: Verify, the Result packet, the Result and `ready` (`flow.verify`, `flow.resultPacket`, `flow.result`, `flow.ready`, their `change.*` aliases, and `flow.next` or `flow.approve` when they run one of them). Its answer is the same `-32800`, and the flow stays at its last step done (0114). The other steps (the interviewer, the diff reader, the scenario writer, the reviser, the checks) have no parts: they stop only as any running call does, above.
  - A model call under way does not finish first: the engine stops waiting for it, and its answer, if it comes, is not used.
- `progress` is sent for each entry a long call writes to the run log. It carries the model calls so far, their cost so far, and the step (the entry's event and its label).
- A step of a Change sends `progress` as each of its parts starts, through the same event. It adds `change`, `step` (the Change's step), `done` and `of` (the parts done, and the parts the step knows of), `what` and `at`. There is one mechanism: `rpc.cancel` aborts the call's signal, which the Change's step reads, and the step's parts come back as `progress`.

## 5. Waits for a person

A call that ends because a person must act gets exit 3. It may end with a result whose status is `needs-human`, or with an error whose `data.waiting` is set. The server then sends `waiting` with the call, the method, the artifact, the reason and, for an open question, its subject and question IDs. The periodic check sends `inbox` when an entry of the inbox is born, changes (it falls due, is delegated or is parked) or goes away. `inbox.list` and `workspace.state` give the whole inbox.

## 6. What an IDE shows

| View | Method |
| --- | --- |
| The tree: briefs, IRs, gates, findings, approvals, changes, the inbox, code people write | `workspace.state`; then the events `workspace`, `finding`, `approval`, `inbox` |
| An IR, as YAML or as its Markdown view | `ir.read {id, view}` |
| Any file of the project: a view, a report, a findings file, generated code | `file.read {path}`. Not `.git/`, not `.sherpa/cache/`, not a link that leaves the root, at most 4 MiB. A file that is not text comes as base64 |
| A flow: its phase on the spine, who must act and on what, its next step | `flow.status {id}`: `{id, mode, flow, entry, phase, step, waiting, next, change, behind?, count}`; `waiting` is `{who, what, act, subject?, approve?, packet?, questions?, why?}` or null (§11) |
| A packet a person approves | in a flow, `flow.status`'s `waiting.packet`, signed with `flow.approve`; outside one, `gate.packet` (G1, G2, G3, G5) |
| Findings | `finding.list`, or `workspace.state.findings` |
| Where an element is named | `ir.refs {id, element}` |
| Graphs | `ir.graph` (Mermaid) |

An IR draft is valid only as the end of its recorded chain of operations (0047). An IDE never writes an IR file itself. It changes one through the engine's operations: `ir.edit` (a person's direct edit), `ir.rename`, `ir.revise`, `scenario.propose`, the steps of a flow.

[The IDE guide](ide-guide.md) is what to build an IDE from: the two flows, the call sequence, where a person acts, the events and the suggested screens.

## 7. Signing

An approval, an answer or a decision is signed with the person's SSH key, `ssh-keygen -Y sign`, by the server on the server's machine. The private key never crosses the wire:

- `key` is a **path** on the server's machine. It names a private key file, or the public key file of a key that `ssh-agent` holds. With no `key`, the server uses the key of the person's settings. A `key` that holds key material (a line break, `BEGIN`, `PRIVATE KEY`, a public key line) is refused with `-32602` before anything runs.
- **The safe flow.** Hold the key in `ssh-agent` with confirmation (`ssh-add -c ~/.ssh/id_ed25519`) and give `key` as the public key's path (`~/.ssh/id_ed25519.pub`). The agent asks the person to confirm each signature, and no file the server opens holds a secret.
- A connection from an address that is not loopback cannot give a person's act (an approval, an answer, a decision): `-32004`; `capabilities.acts` in `rpc.hello` says `local` or `none`. `capabilities.signing` says whether the project signs its acts (0179): `none`, the default, where an act records the git author of the server's machine and the hash of the packet shown and takes no key, or `ssh`, where it is signed with a key on the server's machine and an act with none is refused (exit 5, rule `signing/no-key`).
- An approval is valid only with a signature by a person of the trusted approvers file who has the role it needs, over the packet hash the person was shown (`gate.packet`, then `gate.approve {packet}`). Anything else is refused with `-32000`.
- Every message passes a last guard: one that would carry a private key's armour is not sent, and an error says so.

## 8. Errors and exit codes

Every error carries `data.exit`, the exit code the CLI would give: 0 done or passed, 1 failed, 2 usage, 3 waits for a person, 4 paused, 5 refused. A finished `stage` event carries `exit` for its result. Each method's exit rule is listed with the method.

<!-- generated:errors -->
| Code | Name | When | CLI exit | `data` |
| --- | --- | --- | --- | --- |
| -32700 | parse | the message is not JSON | 2 | — |
| -32600 | request | the message is not a JSON-RPC 2.0 request | 2 | — |
| -32601 | method | there is no such method | 2 | `reserved`: the milestone a reserved name arrives with |
| -32602 | params | a parameter is missing, of the wrong type, not one of its values, or unknown | 2 | `exit` |
| -32000 | engine | the engine refused or failed, with its words | 1; 3 when a person must act (`waiting`); 4 paused (`paused: true`); 5 refused (`stop`, `rule`) | `exit`; `stop` and `paused` when a run stopped; `waiting`, `subject`, `questions` when a person must act; `rule` for a rename refused |
| -32001 | conflict | `base` names a version of the artifact that is no longer the live one | 5 | `exit`, `artifact`, `base`, `live` |
| -32002 | hello | a call came before `rpc.hello` on this connection | 2 | `exit` |
| -32003 | protocol | `rpc.hello` names a version this server does not speak | 2 | `exit`, `server`: the version it speaks |
| -32004 | remote | a method that signs was called from a connection that is not on this machine | 5 | `exit` |
| -32800 | cancelled | the call was cancelled with `rpc.cancel` | 4 | `exit`, `cancelled: true`, `call`, `started` |
<!-- /generated:errors -->

## 9. Events

Every event is a notification of the method `event`, with `params.type`. All of them go to every connection, filtered by the connection's `events` list if it gave one.

<!-- generated:events -->
| `type` | When | Carries |
| --- | --- | --- |
| `stage` | a call that changes the project started, finished, failed or was cancelled | `call`, `method`, `artifact?`, `phase` (started, finished, failed, cancelled), `status?`, `exit?`, `message?`; `request` to the connection that made the call |
| `progress` | a long call wrote an entry of the run log (a model call, a retry, a gate, a generation), or a Change's step started one of its parts | `call`, `method`, `artifact?`, `calls` (model calls so far), `costUsd` (so far), `step` (the entry's event and label, or the Change's step); for a Change's part also `change`, `done`, `of` (parts done and parts known), `what`, `at`; `request` to its connection |
| `finding` | a gate found something, or a person answered or decided a finding | `gate`, `artifact`, `id`, `severity`, `status` |
| `approval` | a person approved at a gate | `gate`, `artifact`, `approval`, `by` |
| `waiting` | a call ended because a person must act (a question, a cap, an exception packet, a Change behind its base): exit 3 | `call`, `method`, `artifact?`, `reason`, `subject?`, `questions?` |
| `workspace` | files the server watches changed: after a call that changes the project, or at the periodic check for a change no call made | `changed`: `[{path, version}]` (`version` null when the file went away), `by`: the call's ID or `outside` |
| `inbox` | at the periodic check, an entry of the inbox was born, changed (due, delegated, parked) or went away | `entries`: `[{change, person, subject, question, status, due?, delegated?, text}]` |
| `release` | a target.* or release.* call changed a setting or the release record; or, at the periodic check, a store floor or signing material falls due (floors within 90 days, signing within 30) | after a call: `call`, `method`, `target?`, `app?`, `exit`; at the check: `entries`: `[{kind: floor\|signing, target?, artifact?, rule?, expires?, message}]` |
| `log` | an entry was written to the run log | `entry`: a model call with tokens and cost, a retry, a stop, a gate, a generation |
<!-- /generated:events -->

## 10. Examples

A gate, its packet and a signed approval, with what the client is told:

```json
→ {"jsonrpc": "2.0", "id": 1, "method": "gate.run", "params": {"gate": "G2", "artifact": "notes.domain"}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "stage", "call": "c2", "method": "gate.run", "artifact": "notes.domain", "phase": "started", "request": 1}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "progress", "call": "c2", "method": "gate.run", "artifact": "notes.domain", "calls": 1, "costUsd": 0.0012, "step": "call g2.rule:notes.domain:TR-1", "request": 1}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "stage", "call": "c2", "method": "gate.run", "artifact": "notes.domain", "phase": "finished", "status": "needs-human", "exit": 3, "request": 1}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "waiting", "call": "c2", "method": "gate.run", "artifact": "notes.domain", "reason": "needs-human", "request": 1}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "workspace", "by": "c2", "changed": [{"path": ".sherpa/findings/G2-notes.domain.yaml", "version": "sha256:…"}]}}
← {"jsonrpc": "2.0", "id": 1, "result": {"gate": "G2", "artifact": "notes.domain", "status": "needs-human", "layers": ["…"]}}
→ {"jsonrpc": "2.0", "id": 2, "method": "gate.packet", "params": {"gate": "G2", "artifact": "notes.domain"}}
← {"jsonrpc": "2.0", "id": 2, "result": {"packet": {"…": "…"}, "packetHash": "sha256:ab12…", "text": "…"}}
→ {"jsonrpc": "2.0", "id": 3, "method": "gate.approve", "params": {"gate": "G2", "artifact": "notes.domain", "packet": "sha256:ab12…", "key": "/Users/me/.ssh/id_ed25519.pub"}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "approval", "gate": "G2", "artifact": "notes.domain", "approval": "G2-notes.domain-…", "by": "me"}}
← {"jsonrpc": "2.0", "id": 3, "result": {"result": {"status": "pass", "…": "…"}, "approval": "G2-notes.domain-…"}}
```

Reading an IR, then renaming in it with the version read. Another client wrote in between, so the rename is refused:

```json
→ {"jsonrpc": "2.0", "id": 4, "method": "ir.read", "params": {"id": "notes.domain"}}
← {"jsonrpc": "2.0", "id": 4, "result": {"id": "notes.domain", "status": "draft", "fileVersion": "sha256:1111…", "text": "…"}}
→ {"jsonrpc": "2.0", "id": 5, "method": "ir.rename", "params": {"id": "notes.domain", "element": "NoteStatus", "to": "NoteState", "base": "sha256:1111…"}}
← {"jsonrpc": "2.0", "id": 5, "error": {"code": -32001, "message": "notes.domain changed since the version you name: …", "data": {"exit": 5, "artifact": "notes.domain", "base": "sha256:1111…", "live": "sha256:2222…"}}}
```

Cancelling a long call:

```json
→ {"jsonrpc": "2.0", "id": 6, "method": "generate.run", "params": {"target": "ios"}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "progress", "call": "c9", "method": "generate.run", "calls": 3, "costUsd": 0.04, "step": "call implement:…", "request": 6}}
→ {"jsonrpc": "2.0", "id": 7, "method": "rpc.cancel", "params": {"id": 6}}
← {"jsonrpc": "2.0", "id": 7, "result": {"call": "c9", "state": "running"}}
← {"jsonrpc": "2.0", "method": "event", "params": {"type": "stage", "call": "c9", "method": "generate.run", "phase": "cancelled", "exit": 4, "request": 6}}
← {"jsonrpc": "2.0", "id": 6, "error": {"code": -32800, "message": "the call c9 was cancelled: …", "data": {"exit": 4, "cancelled": true, "call": "c9", "started": true}}}
```

A change, from the hand edit to the frozen IR: `change.open` → `change.read` → `change.answer` for each kept question → `change.intent` (signed) → `change.scenarios` → `change.packet` → `change.behavior` (signed, with the packet's hash) → `change.revise` → `change.check` → `gate.packet` / `gate.approve` G2 → `ir.freeze` → `generate.run` → `gate.packet` / `gate.approve` G3 for each target → `gate.run` G4. `scripts/ide-client.ts` runs that sequence as a client with no CLI, and `test/ide-client.test.ts` runs it on a copy of the sample.

## 11. The app's delivery (M16), the flow (0170), and what arrives later

**M16** is in the table: `target.show|link|unlink|secret|check` (pack settings, the release record's identity fields), `release.cut|show` (the app's version and build number), `tools.ensure` (the tools the packs pin; `tools.gradle` is a deprecated alias kept for one version), `app.facts`, and G5 through `gate.run|packet|approve` with the artifact `<composition>@<target>[:<env>]`. A secret never crosses the wire: `target.secret` takes only a reference (`keychain:`, `env:`, `file:`), and the command line's `--prompt` has no method. Identity fields and `release.cut` sign with an owner's key, as in §7. After a `target.*` or `release.*` call the server sends `release`. The periodic check sends it too, when a store floor of a pack is past or within 90 days, or when the signing material G5's last approval names expires within 30 days (`RELEASE_CHECK` in `rpc.ts`).

**The flow** (0170, 0171; protocol 1.1.0). A person sees two linear flows, and the Change is the session record underneath both (`.sherpa/changes/CH-n.yaml`, IDs `CH-n`). **Flow A**, from the specification to the code: `flow.start {mode: "create", brief, request}` for a new app from an interview, or `{mode: "create", irs}` from drafts; `{mode: "spec", ir, intent}` for an intent on a frozen feature (signed at once), `{mode: "spec", ir}` from a person's direct edit of a draft (`ir.bump`, then `ir.edit`), or `{mode: "spec", brief, request}` for a new feature from an incremental interview (0172). **Flow B**, from the code to the specification and back: `{mode: "code", target, diff}`; the token rung is tried first, then M8's backport. Both share one spine of phases: `interview`, `brief`, `g1`, (`diff`, `backport`: B only), `ir`, `g2`, `freeze`, `generate`, `g3`, `g4`, `done`. `freeze`, `generate` and `g3` run inside the signed Result, so a flow at rest is at `g2` (waiting for the Result) and then at `g4`.

An IDE loops on `flow.status`: while `waiting` is null it calls `flow.next`, which runs the one next machine step and gives the status after it; when `waiting` is set, the person acts with the method it names (`act`): `flow.answer` (the interviewer's or the diff reader's question), `flow.intent`, `flow.approve` (the brief at G1, the Behavior packet, or the Result: one signature over the hash `waiting.packet` showed), `flow.resolve`, `flow.decide`, `flow.rebase`, or `question.close` for a question about a draft. `waiting.questions` is the shared seam of every question a person answers: the interviewer's, the diff reader's, a divergence, the reviser's, and the guesses of G2's probe (`g2.guess`; 0161: a probe's guess goes to a person at once; the other judges' findings follow the ordinary rule). The machine steps stay public as advanced methods (`flow.read`, `flow.scenarios`, `flow.revise`, `flow.check`, `flow.verify`, `flow.resultPacket`, `flow.result`, `flow.ready`, …). `flow.show`, `flow.count` and `flow.cost` read the record, its decisions and interactions, and its three numbers. A flow started with `worktree` lives in that worktree: its later steps go to a server started there (`sherpa serve --root <worktree>`).

The methods of 1.0, `change.*`, are deprecated aliases of `flow.*` for one version: the same method with the same run, marked `deprecated` with `replacedBy` in `rpc.describe` (`change.start` keeps its 1.0 run, in which `intent` is the one line a Change comes with). No `flow` event is sent: the IDE reads `flow.status` after each call, and on `stage`, `waiting` and `workspace`.

Names that arrive later are reserved, so that a client written today does not take them for something else. A call of a reserved method gets `-32601` with `data.reserved`. When the milestone lands, the name moves into the method table and out of this list, as a minor version.

- The parameter `change` (the Change in whose worktree a call runs, so that one server serves both folders) is reserved on every method that does not declare it.

<!-- generated:reserved -->
| Name | What | Arrives with |
| --- | --- | --- |
| `change` | parameter of every method that does not declare it | a later minor version |
<!-- /generated:reserved -->

## 12. Methods

<!-- generated:methods -->
127 methods, protocol 1.1.0.

| Method | Kind | Command |
| --- | --- | --- |
| [`app.facts`](#m-app-facts) | reads, answered at once | `sherpa app facts <composition> --target <target>` |
| [`approvals.ratify`](#m-approvals-ratify) | writes, in the queue; signs | `sherpa approvals ratify [--key <file>]` |
| [`approvers.list`](#m-approvers-list) | reads, answered at once | `sherpa approvers list` |
| [`approvers.sign`](#m-approvers-sign) | writes, in the queue; signs | `sherpa approvers sign <people.yaml> [--key <file>]` |
| [`approvers.simulate`](#m-approvers-simulate) | writes, in the queue; signs | `sherpa approvers simulate` |
| [`approvers.trust`](#m-approvers-trust) | writes, in the queue | `sherpa approvers trust` |
| [`change.answer`](#m-change-answer) | deprecated: use `flow.answer`; writes, in the queue | `sherpa change answer <CH-n> <Q> <answer>` |
| [`change.behavior`](#m-change-behavior) | deprecated: use `flow.behavior`; writes, in the queue; signs | `sherpa change behavior <CH-n> <hash> [--key <file>]` |
| [`change.check`](#m-change-check) | deprecated: use `flow.check`; writes, in the queue; long: cancellable, with progress | `sherpa change check <CH-n>` |
| [`change.cost`](#m-change-cost) | deprecated: use `flow.cost`; reads, answered at once | `sherpa change cost <CH-n>` |
| [`change.count`](#m-change-count) | deprecated: use `flow.count`; reads, answered at once | `sherpa change count <CH-n>` |
| [`change.decide`](#m-change-decide) | deprecated: use `flow.decide`; writes, in the queue; signs | `sherpa change decide <CH-n> freeze\|close\|park [--key <file>]` |
| [`change.intent`](#m-change-intent) | deprecated: use `flow.intent`; writes, in the queue; signs | `sherpa change intent <CH-n> <text> [--neutral] [--key <file>]` |
| [`change.open`](#m-change-open) | deprecated: use `flow.open`; writes, in the queue | `sherpa change open <target> <patch>\|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]` |
| [`change.packet`](#m-change-packet) | deprecated: use `flow.packet`; reads, answered at once | `sherpa change packet <CH-n>` |
| [`change.packetText`](#m-change-packetText) | deprecated: use `flow.packetText`; reads, answered at once | `sherpa change packet-text <CH-n> <hash>` |
| [`change.read`](#m-change-read) | deprecated: use `flow.read`; writes, in the queue; long: cancellable, with progress | `sherpa change read <CH-n>` |
| [`change.ready`](#m-change-ready) | deprecated: use `flow.ready`; writes, in the queue; long: cancellable, with progress | `sherpa change ready <CH-n>` |
| [`change.rebase`](#m-change-rebase) | deprecated: use `flow.rebase`; writes, in the queue | `sherpa change rebase <CH-n>` |
| [`change.resolve`](#m-change-resolve) | deprecated: use `flow.resolve`; writes, in the queue | `sherpa change resolve <CH-n> <Q> code\|intent\|platform` |
| [`change.result`](#m-change-result) | deprecated: use `flow.result`; writes, in the queue; long: cancellable, with progress; signs | `sherpa change result <CH-n> <hash> [--fate absorbed\|discarded\|platform-only] [--reason <text>] [--key <file>]` |
| [`change.resultPacket`](#m-change-resultPacket) | deprecated: use `flow.resultPacket`; writes, in the queue; long: cancellable, with progress | `sherpa change result-packet <CH-n> [--fate absorbed\|discarded\|platform-only] [--reason <text>]` |
| [`change.revise`](#m-change-revise) | deprecated: use `flow.revise`; writes, in the queue; long: cancellable, with progress | `sherpa change revise <CH-n>` |
| [`change.scenarios`](#m-change-scenarios) | deprecated: use `flow.scenarios`; writes, in the queue; long: cancellable, with progress | `sherpa change scenarios <CH-n>` |
| [`change.show`](#m-change-show) | deprecated: use `flow.show`; reads, answered at once | `sherpa change show [<CH-n>]` |
| [`change.start`](#m-change-start) | deprecated: use `flow.start`; writes, in the queue | `sherpa change start <target> <patch>\|--diff-file <file> [--branch] [--worktree <dir>] [--intent <text>] [--blind] [--ir <id>] · change start --spec <IR> [--branch] [--worktree <dir>]` |
| [`change.status`](#m-change-status) | deprecated: use `flow.status`; reads, answered at once | `sherpa change status <CH-n>` |
| [`change.verify`](#m-change-verify) | deprecated: use `flow.verify`; writes, in the queue; long: cancellable, with progress | `sherpa change verify <CH-n>` |
| [`decision.add`](#m-decision-add) | writes, in the queue; signs | `sherpa decision add <log> <text> [--supersedes <D-n>] [--side spec\|code] [--touches <a,b>] [--key <file>]` |
| [`delivery.show`](#m-delivery-show) | reads, answered at once | `sherpa delivery show [<app>]` |
| [`drift.check`](#m-drift-check) | reads, answered at once | `sherpa drift [--target <target>]` |
| [`drift.restore`](#m-drift-restore) | writes, in the queue | `sherpa drift [--target <target>] --restore` |
| [`e1.table`](#m-e1-table) | writes, in the queue | `sherpa e1 table` |
| [`eval.blocked`](#m-eval-blocked) | reads, answered at once | `sherpa eval --blocked` |
| [`eval.canary`](#m-eval-canary) | writes, in the queue; long: cancellable, with progress | `sherpa eval --canary [--case <ids>] [--keep]` |
| [`eval.check`](#m-eval-check) | reads, answered at once | `sherpa eval --check` |
| [`eval.run`](#m-eval-run) | writes, in the queue; long: cancellable, with progress; signs | `sherpa eval [--case <id,...>] [--keep] [--accept [--key <file>]]` |
| [`expect.check`](#m-expect-check) | reads, answered at once | `sherpa expect check <IR> <file>` |
| [`expect.transcribe`](#m-expect-transcribe) | writes, in the queue; long: cancellable, with progress | `sherpa expect transcribe <IR> <file>` |
| [`file.read`](#m-file-read) | reads, answered at once | `sherpa file read <path>` |
| [`finding.answer`](#m-finding-answer) | writes, in the queue | `sherpa finding accept\|reject <gate> <artifact> <id> [--evidence <text>]` |
| [`finding.decide`](#m-finding-decide) | writes, in the queue; signs | `sherpa finding uphold\|dismiss <gate> <artifact> <id> --reason <text> [--key <file>]` |
| [`finding.list`](#m-finding-list) | reads, answered at once | `sherpa finding list <G1\|G2\|G3> <artifact>` |
| [`flow.answer`](#m-flow-answer) | writes, in the queue | `sherpa flow answer <CH-n> <answer> [--question <Q>]` |
| [`flow.approve`](#m-flow-approve) | writes, in the queue; long: cancellable, with progress; signs | `sherpa flow approve <CH-n> <hash> [--fate absorbed\|discarded\|platform-only] [--reason <text>] [--key <file>]` |
| [`flow.behavior`](#m-flow-behavior) | writes, in the queue; signs | `sherpa flow behavior <CH-n> <hash> [--key <file>]` |
| [`flow.check`](#m-flow-check) | writes, in the queue; long: cancellable, with progress | `sherpa flow check <CH-n>` |
| [`flow.cost`](#m-flow-cost) | reads, answered at once | `sherpa flow cost <CH-n>` |
| [`flow.count`](#m-flow-count) | reads, answered at once | `sherpa flow count <CH-n>` |
| [`flow.decide`](#m-flow-decide) | writes, in the queue; signs | `sherpa flow decide <CH-n> freeze\|close\|park [--key <file>]` |
| [`flow.intent`](#m-flow-intent) | writes, in the queue; signs | `sherpa flow intent <CH-n> <text> [--neutral] [--key <file>]` |
| [`flow.next`](#m-flow-next) | writes, in the queue; long: cancellable, with progress | `sherpa flow next <CH-n>` |
| [`flow.open`](#m-flow-open) | writes, in the queue | `sherpa flow open <target> <patch>\|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]` |
| [`flow.packet`](#m-flow-packet) | reads, answered at once | `sherpa flow packet <CH-n>` |
| [`flow.packetText`](#m-flow-packetText) | reads, answered at once | `sherpa flow packet-text <CH-n> <hash>` |
| [`flow.read`](#m-flow-read) | writes, in the queue; long: cancellable, with progress | `sherpa flow read <CH-n>` |
| [`flow.ready`](#m-flow-ready) | writes, in the queue; long: cancellable, with progress | `sherpa flow ready <CH-n>` |
| [`flow.rebase`](#m-flow-rebase) | writes, in the queue | `sherpa flow rebase <CH-n>` |
| [`flow.resolve`](#m-flow-resolve) | writes, in the queue | `sherpa flow resolve <CH-n> <Q> code\|intent\|platform` |
| [`flow.result`](#m-flow-result) | writes, in the queue; long: cancellable, with progress; signs | `sherpa flow result <CH-n> <hash> [--fate absorbed\|discarded\|platform-only] [--reason <text>] [--key <file>]` |
| [`flow.resultPacket`](#m-flow-resultPacket) | writes, in the queue; long: cancellable, with progress | `sherpa flow result-packet <CH-n> [--fate absorbed\|discarded\|platform-only] [--reason <text>]` |
| [`flow.revise`](#m-flow-revise) | writes, in the queue; long: cancellable, with progress | `sherpa flow revise <CH-n>` |
| [`flow.scenarios`](#m-flow-scenarios) | writes, in the queue; long: cancellable, with progress | `sherpa flow scenarios <CH-n>` |
| [`flow.show`](#m-flow-show) | reads, answered at once | `sherpa flow show [<CH-n>]` |
| [`flow.start`](#m-flow-start) | writes, in the queue; signs | `sherpa flow create <brief> --request <text> · flow create --irs <a,b> · flow spec <intent> --ir <IR> [--key <file>] · flow spec --ir <IR> · flow spec <request> --brief <brief> · flow code <target> <patch>\|--diff-file <file> [--intent <text>] [--blind] [--ir <id>] [--branch] [--worktree <dir>]` |
| [`flow.status`](#m-flow-status) | reads, answered at once | `sherpa flow status <CH-n>` |
| [`flow.verify`](#m-flow-verify) | writes, in the queue; long: cancellable, with progress | `sherpa flow verify <CH-n>` |
| [`gate.approve`](#m-gate-approve) | writes, in the queue; long: cancellable, with progress; signs | `sherpa gate approve <G1\|G2\|G3\|G5> <artifact> [--target <target>] --packet <hash> [--key <file>]` |
| [`gate.packet`](#m-gate-packet) | writes, in the queue; long: cancellable, with progress | `sherpa gate packet <G1\|G2\|G3\|G5> <artifact> [--target <target>]` |
| [`gate.run`](#m-gate-run) | writes, in the queue; long: cancellable, with progress | `sherpa gate run <G1\|G2\|G3\|G4\|G5> <artifact> [--target <target>]` |
| [`generate.coldProof`](#m-generate-coldProof) | writes, in the queue; long: cancellable, with progress | `sherpa generate --target <target> --cold --proof [--k <n>] [--units <a,b>]` |
| [`generate.plan`](#m-generate-plan) | reads, answered at once | `sherpa generate --target <target> --plan` |
| [`generate.reuse`](#m-generate-reuse) | writes, in the queue | `sherpa generate --target <target> --reuse <folder>` |
| [`generate.run`](#m-generate-run) | writes, in the queue; long: cancellable, with progress | `sherpa generate [<IR>] --target <target> [--cold]` |
| [`hand.adopt`](#m-hand-adopt) | writes, in the queue; long: cancellable, with progress; signs | `sherpa hand adopt <file> --target <target> --rung <seed\|unit> [--reason <reason>] [--owner <person>] [--key <file>]` |
| [`hand.cap`](#m-hand-cap) | writes, in the queue; signs | `sherpa hand cap <IR> --target <target> [--key <file>]` |
| [`hand.decide`](#m-hand-decide) | writes, in the queue; long: cancellable, with progress; signs | `sherpa hand decide <file> <keep\|accept\|adapt> --target <target> [--key <file>]` |
| [`hand.declare`](#m-hand-declare) | writes, in the queue | `sherpa hand declare <file> --target <target> [--note <text>]` |
| [`hand.list`](#m-hand-list) | reads, answered at once | `sherpa hand list` |
| [`hand.notify`](#m-hand-notify) | writes, in the queue | `sherpa hand notify` |
| [`hook.install`](#m-hook-install) | writes, in the queue | `sherpa hook install` |
| [`inbox.list`](#m-inbox-list) | reads, answered at once | `sherpa inbox list` |
| [`inbox.notify`](#m-inbox-notify) | writes, in the queue | `sherpa inbox notify` |
| [`inbox.reopen`](#m-inbox-reopen) | writes, in the queue; signs | `sherpa inbox reopen <brief\|IR> <id> [--key <file>]` |
| [`interview.run`](#m-interview-run) | writes, in the queue; long: cancellable, with progress | `sherpa interview <brief> [--request <text>] [--answer <text>] [--fixture <file>]` |
| [`ir.bump`](#m-ir-bump) | writes, in the queue | `sherpa ir bump <IR> <patch\|minor\|major>` |
| [`ir.check`](#m-ir-check) | reads, answered at once | `sherpa ir check` |
| [`ir.edit`](#m-ir-edit) | writes, in the queue | `sherpa ir edit <IR> <operations.yaml>` |
| [`ir.freeze`](#m-ir-freeze) | writes, in the queue; long: cancellable, with progress | `sherpa ir freeze <IR>` |
| [`ir.graph`](#m-ir-graph) | reads, answered at once | `sherpa ir graph [<IR>]` |
| [`ir.link`](#m-ir-link) | writes, in the queue | `sherpa ir link` |
| [`ir.read`](#m-ir-read) | reads, answered at once | `sherpa ir read <IR> [--view yaml\|markdown]` |
| [`ir.refs`](#m-ir-refs) | reads, answered at once | `sherpa ir refs <IR> <element>` |
| [`ir.rename`](#m-ir-rename) | writes, in the queue | `sherpa ir rename <IR> <element> <new>` |
| [`ir.replay`](#m-ir-replay) | reads, answered at once | `sherpa ir replay [<IR>]` |
| [`ir.revise`](#m-ir-revise) | writes, in the queue; long: cancellable, with progress | `sherpa ir revise <IR>` |
| [`ir.vectors`](#m-ir-vectors) | reads, answered at once | `sherpa ir vectors <IR>` |
| [`ir.view`](#m-ir-view) | writes, in the queue | `sherpa ir view` |
| [`ir.views`](#m-ir-views) | reads, answered at once | `sherpa ir views <IR>` |
| [`ir.write`](#m-ir-write) | writes, in the queue; long: cancellable, with progress | `sherpa ir write <brief>` |
| [`library.surface`](#m-library-surface) | reads, answered at once | `sherpa library surface <app> --target <t>` |
| [`lock.migrate`](#m-lock-migrate) | writes, in the queue | `sherpa lock migrate [--target <target>]` |
| [`metrics`](#m-metrics) | reads, answered at once | `sherpa metrics [--run <run>]` |
| [`pack.install`](#m-pack-install) | writes, in the queue | `sherpa pack install <target> [--force]` |
| [`policy.show`](#m-policy-show) | reads, answered at once | `sherpa policy show <IR> [--version <v>]` |
| [`policy.showG3`](#m-policy-showG3) | reads, answered at once | `sherpa policy show <IR> --gate G3 [--target <target>]` |
| [`question.close`](#m-question-close) | writes, in the queue; signs | `sherpa question close <brief\|IR> <id> [--answer <text>] [--convention <text>] [--key <file>]` |
| [`release.cut`](#m-release-cut) | writes, in the queue; signs | `sherpa release cut <app> <version> [--key <file>]` |
| [`release.propose`](#m-release-propose) | reads, answered at once | `sherpa release propose [<app>]` |
| [`release.show`](#m-release-show) | reads, answered at once | `sherpa release show [<app>]` |
| [`replay.run`](#m-replay-run) | reads, answered at once | `sherpa replay` |
| [`rpc.cancel`](#m-rpc-cancel) | reads, answered at once | — |
| [`rpc.describe`](#m-rpc-describe) | reads, answered at once | — |
| [`rpc.hello`](#m-rpc-hello) | reads, answered at once | — |
| [`rpc.methods`](#m-rpc-methods) | reads, answered at once | — |
| [`scenario.propose`](#m-scenario-propose) | writes, in the queue; long: cancellable, with progress | `sherpa scenario propose <IR> [--intent <text>]` |
| [`status`](#m-status) | reads, answered at once | `sherpa status` |
| [`target.check`](#m-target-check) | writes, in the queue; long: cancellable, with progress | `sherpa target check [<target>] [--app <composition>] [--env <env>] [--online]` |
| [`target.link`](#m-target-link) | writes, in the queue; signs | `sherpa target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--per-project] [--key <file>]` |
| [`target.secret`](#m-target-secret) | writes, in the queue | `sherpa target secret <target> <field> (--ref <ref> \| --prompt)` |
| [`target.show`](#m-target-show) | reads, answered at once | `sherpa target show [<target>] [--app <composition>] [--env <env>] [--group <g>]` |
| [`target.unlink`](#m-target-unlink) | writes, in the queue; signs | `sherpa target unlink <target> <field>[@<env>] ... [--app <composition>] [--per-project] [--key <file>]` |
| [`tools.ensure`](#m-tools-ensure) | writes, in the queue; long: cancellable, with progress | `sherpa tools ensure [<target>] [--tool <name>]` |
| [`tools.gradle`](#m-tools-gradle) | writes, in the queue; long: cancellable, with progress | `sherpa tools gradle [--version <v>]` |
| [`vectors.write`](#m-vectors-write) | writes, in the queue | `sherpa vectors write <IR>` |
| [`walks.write`](#m-walks-write) | writes, in the queue | `sherpa walks write <IR>` |
| [`workspace.state`](#m-workspace-state) | reads, answered at once | `sherpa workspace` |

### app

#### <a id="m-app-facts"></a>`app.facts`

The neutral facts of an app on a target, as the project templates and G4 read them: capabilities, data, ports, icon, languages.

- **Command:** `sherpa app facts <composition> --target <target>`
- **Kind:** reads, answered at once
- **Result:** The app's facts
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `app` | string | yes | The composition |
| `target` | string | yes | The target |

### approvals

#### <a id="m-approvals-ratify"></a>`approvals.ratify`

Accepts once the approvals and the G0 baseline made before M6a.

- **Command:** `sherpa approvals ratify [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{records, baseline}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

### approvers

#### <a id="m-approvers-list"></a>`approvers.list`

Who may approve, and whether the approvers file holds and is trusted here.

- **Command:** `sherpa approvers list`
- **Kind:** reads, answered at once
- **Result:** `{ok, people, versions, problems}`
- **Exit:** 0 when `ok`, else 1

No parameters.

#### <a id="m-approvers-sign"></a>`approvers.sign`

Signs the next version of the approvers file (a listed person's key).

- **Command:** `sherpa approvers sign <people.yaml> [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{path, version, root?}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `people` | string (path) | yes | The file of people |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-approvers-simulate"></a>`approvers.simulate`

On a copy with no approvers file: a throwaway signer, simulated-owner.

- **Command:** `sherpa approvers simulate`
- **Kind:** writes, in the queue; signs
- **Result:** `{key, person, ratified}`
- **Exit:** 0

No parameters.

#### <a id="m-approvers-trust"></a>`approvers.trust`

Trusts, in the person's settings, the first version of this project's approvers file.

- **Command:** `sherpa approvers trust`
- **Kind:** writes, in the queue
- **Result:** `{root, settings}`
- **Exit:** 0

No parameters.

### change

#### <a id="m-change-answer"></a>`change.answer`

Deprecated alias of flow.answer, for one version (0171). Answers what the flow asks: the interviewer's question, or a question of the diff reader.

- **Command:** `sherpa change answer <CH-n> <Q> <answer>`
- **Kind:** deprecated: use `flow.answer`; writes, in the queue
- **Result:** The flow's status after the answer
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow |
| `answer` | string | yes | The answer, in the person's words, a number of an option, or default |
| `question` | string | no | The question's ID (T-n of the interview; Q1, Q2, … of the diff reader and of a divergence); needed when several are open |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-behavior"></a>`change.behavior`

Deprecated alias of flow.behavior, for one version (0171). Signs the Behavior packet the person was shown; its new scenarios are locked.

- **Command:** `sherpa change behavior <CH-n> <hash> [--key <file>]`
- **Kind:** deprecated: use `flow.behavior`; writes, in the queue; signs
- **Result:** The round, with its Behavior signature
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `packet` | string | yes | The hash of the packet shown |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-check"></a>`change.check`

Deprecated alias of flow.check, for one version (0171). The three checks on the code: C2, C3 and the walks.

- **Command:** `sherpa change check <CH-n>`
- **Kind:** deprecated: use `flow.check`; writes, in the queue; long: cancellable, with progress
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-cost"></a>`change.cost`

Deprecated alias of flow.cost, for one version (0171). The three numbers of a Change: dollars, machine minutes and people.

- **Command:** `sherpa change cost <CH-n>`
- **Kind:** deprecated: use `flow.cost`; reads, answered at once
- **Result:** `{change, costUsd, machineMinutes, people}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |

#### <a id="m-change-count"></a>`change.count`

Deprecated alias of flow.count, for one version (0171). The decisions and interactions of a Change, with human minutes (an upper estimate).

- **Command:** `sherpa change count <CH-n>`
- **Kind:** deprecated: use `flow.count`; reads, answered at once
- **Result:** `{decisions, interactions, humanMinutes, items}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |

#### <a id="m-change-decide"></a>`change.decide`

Deprecated alias of flow.decide, for one version (0171). A person decides a change's exception packet, signed: `freeze` makes it ready; `close` and `park` both close it (status `closed`), and differ only in the outcome's words.

- **Command:** `sherpa change decide <CH-n> freeze|close|park [--key <file>]`
- **Kind:** deprecated: use `flow.decide`; writes, in the queue; signs
- **Result:** The change's record
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `choice` | `"freeze"` \| `"close"` \| `"park"` | yes | The decision |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-intent"></a>`change.intent`

Deprecated alias of flow.intent, for one version (0171). The person's intent, in their own words, signed.

- **Command:** `sherpa change intent <CH-n> <text> [--neutral] [--key <file>]`
- **Kind:** deprecated: use `flow.intent`; writes, in the queue; signs
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `text` | string | yes | The intent |
| `neutral` | boolean | no | The person means no change of behavior |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-open"></a>`change.open`

Deprecated alias of flow.open, for one version (0171). Opens a change from a diff of a target's code.

- **Command:** `sherpa change open <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]`
- **Kind:** deprecated: use `flow.open`; writes, in the queue
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target whose code was edited |
| `diff` | string | no | The diff, as text |
| `diffFile` | string (path) | no | The diff, as a file |
| `intent` | string | no | The one line the change comes with |
| `blind` | boolean | no | The blind arm of E1: the reader gets the IR and the intent only |
| `ir` | string | no | The IR it backports into, when the lock cannot say |

#### <a id="m-change-packet"></a>`change.packet`

Deprecated alias of flow.packet, for one version (0171). The Behavior packet of a change, in words, and its hash.

- **Command:** `sherpa change packet <CH-n>`
- **Kind:** deprecated: use `flow.packet`; reads, answered at once
- **Result:** `{text, hash, problems}`
- **Exit:** 1 when the packet is not in words, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |

#### <a id="m-change-packetText"></a>`change.packetText`

Deprecated alias of flow.packetText, for one version (0171). A packet a flow staged (G1, Behavior, Result), as the person was shown it: its text and its object, kept by hash with the flow (S1-12); after a restart too.

- **Command:** `sherpa change packet-text <CH-n> <hash>`
- **Kind:** deprecated: use `flow.packetText`; reads, answered at once
- **Result:** `{id, hash, text, object}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow |
| `hash` | string | yes | The packet's hash, as `waiting.packet` gave it |

#### <a id="m-change-read"></a>`change.read`

Deprecated alias of flow.read, for one version (0171). The diff reader reads the change and asks.

- **Command:** `sherpa change read <CH-n>`
- **Kind:** deprecated: use `flow.read`; writes, in the queue; long: cancellable, with progress
- **Result:** `{kept, refused}`: the questions kept, and why others were dropped
- **Exit:** as the change's record after the step: 3 waits for a person, 1 disagrees, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change, CH-n |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-ready"></a>`change.ready`

Deprecated alias of flow.ready, for one version (0171). G4 on every composition that holds the IR, every decision holds, the base did not move: the Change is done; refused otherwise.

- **Command:** `sherpa change ready <CH-n>`
- **Kind:** deprecated: use `flow.ready`; writes, in the queue; long: cancellable, with progress
- **Result:** `{change, g4, count}`
- **Exit:** 0 when the Change is done, else as its record

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-rebase"></a>`change.rebase`

Deprecated alias of flow.rebase, for one version (0171). Takes the new base of a Change that is behind and sends it back to the first decision it lost.

- **Command:** `sherpa change rebase <CH-n>`
- **Kind:** deprecated: use `flow.rebase`; writes, in the queue
- **Result:** The Change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-resolve"></a>`change.resolve`

Deprecated alias of flow.resolve, for one version (0171). Answers a divergence: the code is right, the intent is, or the platform.

- **Command:** `sherpa change resolve <CH-n> <Q> code|intent|platform`
- **Kind:** deprecated: use `flow.resolve`; writes, in the queue
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `question` | string | yes | The divergence's question |
| `answer` | `"code"` \| `"intent"` \| `"platform"` | yes | Which is right |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-result"></a>`change.result`

Deprecated alias of flow.result, for one version (0171). The Result decision: one signature over the packet's hash, then the freeze, the code and every G3 approval it named.

- **Command:** `sherpa change result <CH-n> <hash> [--fate absorbed|discarded|platform-only] [--reason <text>] [--key <file>]`
- **Kind:** deprecated: use `flow.result`; writes, in the queue; long: cancellable, with progress; signs
- **Result:** The Change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `packet` | string | yes | The hash of the Result packet shown |
| `fate` | `"absorbed"` \| `"discarded"` \| `"platform-only"` | no | What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash |
| `reason` | string | no | A platform-only outcome's reason |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-resultPacket"></a>`change.resultPacket`

Deprecated alias of flow.resultPacket, for one version (0171). The Result packet: everything the Change does after its loop, staged in a copy and told in words, and its hash (0111).

- **Command:** `sherpa change result-packet <CH-n> [--fate absorbed|discarded|platform-only] [--reason <text>]`
- **Kind:** deprecated: use `flow.resultPacket`; writes, in the queue; long: cancellable, with progress
- **Result:** `{text, hash, result, problems}`
- **Exit:** 1 when the packet is not in words, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `fate` | `"absorbed"` \| `"discarded"` \| `"platform-only"` | no | What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash |
| `reason` | string | no | A platform-only outcome's reason: neutral or platform-quirk |

#### <a id="m-change-revise"></a>`change.revise`

Deprecated alias of flow.revise, for one version (0171). The reviser revises the draft for the change.

- **Command:** `sherpa change revise <CH-n>`
- **Kind:** deprecated: use `flow.revise`; writes, in the queue; long: cancellable, with progress
- **Result:** `{answers, questions, refused, applied, ok}`
- **Exit:** 1 when the revision failed, else as the change's record

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-scenarios"></a>`change.scenarios`

Deprecated alias of flow.scenarios, for one version (0171). The scenario writer proposes the change's scenarios; those that discriminate nothing are left out.

- **Command:** `sherpa change scenarios <CH-n>`
- **Kind:** deprecated: use `flow.scenarios`; writes, in the queue; long: cancellable, with progress
- **Result:** `{added, dropped, refused, status}`
- **Exit:** as the change's record after the step: 3 waits for a person, 1 disagrees, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-change-show"></a>`change.show`

Deprecated alias of flow.show, for one version (0171). A change's record, or every change's.

- **Command:** `sherpa change show [<CH-n>]`
- **Kind:** deprecated: use `flow.show`; reads, answered at once
- **Result:** A list of change records
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | no | The change; absent: every one |

#### <a id="m-change-start"></a>`change.start`

Deprecated alias of flow.start, for one version (0171). Starts a Change (M13, 0110): Code mode from a diff of one target's code, the token rung tried first; Spec mode on a frozen feature, with no diff.

- **Command:** `sherpa change start <target> <patch>|--diff-file <file> [--branch] [--worktree <dir>] [--intent <text>] [--blind] [--ir <id>] · change start --spec <IR> [--branch] [--worktree <dir>]`
- **Kind:** deprecated: use `flow.start`; writes, in the queue
- **Result:** The Change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `mode` | `"code"` \| `"spec"` | no | code (the default) or spec |
| `target` | string | no | Code mode: the target whose code was edited |
| `diff` | string | no | Code mode: the diff, as text |
| `diffFile` | string (path) | no | Code mode: the diff, as a file |
| `ir` | string | no | Spec mode: the frozen feature; Code mode: the IR it backports into, when the lock cannot say |
| `intent` | string | no | The one line the Change comes with |
| `blind` | boolean | no | The blind arm of E1 |
| `branch` | boolean | no | Makes the branch change/<CH-n> and works on it |
| `worktree` | string (path) | no | Makes a git worktree there on change/<CH-n>; the Change lives in it, so its later steps go to a server on that folder |
| `id` | string | no | The Change's ID; the next CH-n when absent |

#### <a id="m-change-status"></a>`change.status`

Deprecated alias of flow.status, for one version (0171). Where a flow stands: its phase on the shared spine, its step, who must act and on what (`waiting`, with `questions?`), its one next machine step, and the record underneath.

- **Command:** `sherpa change status <CH-n>`
- **Kind:** deprecated: use `flow.status`; reads, answered at once
- **Result:** `{id, mode, flow, entry, phase, step, waiting: {who, what, act, subject?, approve?, packet?, questions?, why?} | null, next, change, behind?, count}`; `change` is the record, as `change.status` gave it
- **Exit:** 3 when a person must act or the flow is behind its base, 1 when it disagrees, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow, CH-n |

#### <a id="m-change-verify"></a>`change.verify`

Deprecated alias of flow.verify, for one version (0171). Verify: the deterministic checks on the draft block, the judges' findings advise (0113); in Spec mode a pass makes the Change ready.

- **Command:** `sherpa change verify <CH-n>`
- **Kind:** deprecated: use `flow.verify`; writes, in the queue; long: cancellable, with progress
- **Result:** `{at, hash, ok, blocking, advisory, machineMs}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### decision

#### <a id="m-decision-add"></a>`decision.add`

Appends a signed decision to a decision log.

- **Command:** `sherpa decision add <log> <text> [--supersedes <D-n>] [--side spec|code] [--touches <a,b>] [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{id}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `log` | string | yes | The decision log |
| `decision` | string | yes | The decision |
| `supersedes` | string | no | The decision it supersedes |
| `rejected` | string[] | no | The options rejected |
| `side` | `"spec"` \| `"code"` | no | Which side it decides |
| `touches` | string[] | no | What it touches |
| `change` | string | no | The change it belongs to |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

### delivery

#### <a id="m-delivery-show"></a>`delivery.show`

How each target delivers the composition (app or library form) and where that comes from: the brief, the config or the default (M17).

- **Command:** `sherpa delivery show [<app>]`
- **Kind:** reads, answered at once
- **Result:** `{app, targets: {<t>: {form, source, offered, brief?, config?}}}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `app` | string | no | The composition; the only one when absent |

### drift

#### <a id="m-drift-check"></a>`drift.check`

Where generated code is not what the engine wrote.

- **Command:** `sherpa drift [--target <target>]`
- **Kind:** reads, answered at once
- **Result:** `{entries}`
- **Exit:** 1 when a file was edited, is missing or unknown, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | no | One target |

#### <a id="m-drift-restore"></a>`drift.restore`

Puts back what the engine wrote, where it can.

- **Command:** `sherpa drift [--target <target>] --restore`
- **Kind:** writes, in the queue
- **Result:** `{restored, left}`
- **Exit:** 1 when something is left, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | no | One target |

### e1

#### <a id="m-e1-table"></a>`e1.table`

E1's table per change, written to .sherpa/reports/e1.*.

- **Command:** `sherpa e1 table`
- **Kind:** writes, in the queue
- **Result:** `{rows, report, table}`
- **Exit:** 0

No parameters.

### eval

#### <a id="m-eval-blocked"></a>`eval.blocked`

The roles a real run may not call now, each with what changed since the baseline.

- **Command:** `sherpa eval --blocked`
- **Kind:** reads, answered at once
- **Result:** role → what changed
- **Exit:** 1 when a role is blocked, else 0

No parameters.

#### <a id="m-eval-canary"></a>`eval.canary`

Runs the judges' cases again and compares each with the baseline; accepts nothing.

- **Command:** `sherpa eval --canary [--case <ids>] [--keep]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{canary, path}`
- **Exit:** 0 when `status` is pass, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `cases` | string[] | no | Only these cases |
| `keep` | boolean | no | Keep the copies |

#### <a id="m-eval-check"></a>`eval.check`

Whether anything G0 watches changed since the baseline.

- **Command:** `sherpa eval --check`
- **Kind:** reads, answered at once
- **Result:** `{ok, changed, baseline}`
- **Exit:** 0 when `ok`, else 1

No parameters.

#### <a id="m-eval-run"></a>`eval.run`

G0: runs the golden cases against the accepted baseline; with accept, signs a passing result as the new one.

- **Command:** `sherpa eval [--case <id,...>] [--keep] [--accept [--key <file>]]`
- **Kind:** writes, in the queue; long: cancellable, with progress; signs
- **Result:** `{status, cases, summary, baseline, regressed, accepted?}`
- **Exit:** 0 when `status` is pass, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `cases` | string[] | no | Only these cases |
| `keep` | boolean | no | Keep the copies |
| `accept` | boolean | no | Sign a passing result as the baseline |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

### expect

#### <a id="m-expect-check"></a>`expect.check`

Runs transcribed scenarios on the frozen IR in the interpreter.

- **Command:** `sherpa expect check <IR> <file>`
- **Kind:** reads, answered at once
- **Result:** `{ir, version, results}`
- **Exit:** 0 when every scenario passes, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `ir` | string | yes | The frozen IR |
| `scenarios` | object[] | yes | The scenarios to run |

#### <a id="m-expect-transcribe"></a>`expect.transcribe`

The scenario writer turns an expectation held aside into scenarios.

- **Command:** `sherpa expect transcribe <IR> <file>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{scenarios, refused}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `ir` | string | yes | The frozen IR |
| `text` | string | yes | The expectation, as text |

### file

#### <a id="m-file-read"></a>`file.read`

A file of the project, for an IDE that shows it: an IR, a view, a report, generated code; not in .git or the cache, at most 4 MiB.

- **Command:** `sherpa file read <path>`
- **Kind:** reads, answered at once
- **Result:** `{path, version, size, encoding, text}`; `encoding` is base64 for a file that is not text
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `path` | string | yes | The file, relative to the project's root (or absolute, under it) |

### finding

#### <a id="m-finding-answer"></a>`finding.answer`

Accepts or rejects a finding, with evidence.

- **Command:** `sherpa finding accept|reject <gate> <artifact> <id> [--evidence <text>]`
- **Kind:** writes, in the queue
- **Result:** The finding
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `gate` | `"G1"` \| `"G2"` \| `"G3"` \| `"G5"` | yes | The gate |
| `artifact` | string | yes | The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5 |
| `target` | string | no | The target, for G3: the artifact is then `<IR>@<target>` |
| `id` | string | yes | The finding |
| `action` | `"accept"` \| `"reject"` | yes | The answer |
| `evidence` | string | no | Why |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-finding-decide"></a>`finding.decide`

Upholds or dismisses a finding, with a reason, signed.

- **Command:** `sherpa finding uphold|dismiss <gate> <artifact> <id> --reason <text> [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** The finding
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `gate` | `"G1"` \| `"G2"` \| `"G3"` \| `"G5"` | yes | The gate |
| `artifact` | string | yes | The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5 |
| `target` | string | no | The target, for G3: the artifact is then `<IR>@<target>` |
| `id` | string | yes | The finding |
| `action` | `"uphold"` \| `"dismiss"` | yes | The decision |
| `reason` | string | yes | Why |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-finding-list"></a>`finding.list`

The findings of a gate on an artifact.

- **Command:** `sherpa finding list <G1|G2|G3> <artifact>`
- **Kind:** reads, answered at once
- **Result:** `{findings}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `gate` | `"G1"` \| `"G2"` \| `"G3"` \| `"G5"` | yes | The gate |
| `artifact` | string | yes | The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5 |
| `target` | string | no | The target, for G3: the artifact is then `<IR>@<target>` |

### flow

#### <a id="m-flow-answer"></a>`flow.answer`

Answers what the flow asks: the interviewer's question, or a question of the diff reader.

- **Command:** `sherpa flow answer <CH-n> <answer> [--question <Q>]`
- **Kind:** writes, in the queue
- **Result:** The flow's status after the answer
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow |
| `answer` | string | yes | The answer, in the person's words, a number of an option, or default |
| `question` | string | no | The question's ID (T-n of the interview; Q1, Q2, … of the diff reader and of a divergence); needed when several are open |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-approve"></a>`flow.approve`

Signs what the flow waits for: the brief at G1, the Behavior packet, or the Result (one signature: the freezes, the code of both targets and every G3 approval); the packet is the one the person was shown.

- **Command:** `sherpa flow approve <CH-n> <hash> [--fate absorbed|discarded|platform-only] [--reason <text>] [--key <file>]`
- **Kind:** writes, in the queue; long: cancellable, with progress; signs
- **Result:** The flow's status after the signature
- **Exit:** 3 when a person must act after it, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow |
| `packet` | string | yes | The hash of the packet shown, as `flow.status` gave it in `waiting.packet` |
| `fate` | `"absorbed"` \| `"discarded"` \| `"platform-only"` | no | What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash |
| `reason` | string | no | A platform-only outcome's reason |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-behavior"></a>`flow.behavior`

Signs the Behavior packet the person was shown; its new scenarios are locked.

- **Command:** `sherpa flow behavior <CH-n> <hash> [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** The round, with its Behavior signature
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `packet` | string | yes | The hash of the packet shown |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-check"></a>`flow.check`

The three checks on the code: C2, C3 and the walks.

- **Command:** `sherpa flow check <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-cost"></a>`flow.cost`

The three numbers of a Change: dollars, machine minutes and people.

- **Command:** `sherpa flow cost <CH-n>`
- **Kind:** reads, answered at once
- **Result:** `{change, costUsd, machineMinutes, people}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |

#### <a id="m-flow-count"></a>`flow.count`

The decisions and interactions of a Change, with human minutes (an upper estimate).

- **Command:** `sherpa flow count <CH-n>`
- **Kind:** reads, answered at once
- **Result:** `{decisions, interactions, humanMinutes, items}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |

#### <a id="m-flow-decide"></a>`flow.decide`

A person decides a change's exception packet, signed: `freeze` makes it ready; `close` and `park` both close it (status `closed`), and differ only in the outcome's words.

- **Command:** `sherpa flow decide <CH-n> freeze|close|park [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** The change's record
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `choice` | `"freeze"` \| `"close"` \| `"park"` | yes | The decision |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-intent"></a>`flow.intent`

The person's intent, in their own words, signed.

- **Command:** `sherpa flow intent <CH-n> <text> [--neutral] [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `text` | string | yes | The intent |
| `neutral` | boolean | no | The person means no change of behavior |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-next"></a>`flow.next`

Runs the one next machine step of a flow (the interviewer, G1's packet, the IR writer, the scenario writer, the reviser, Verify, the diff reader, the checks, the Result packet, G4) and says who must act after it; runs nothing while a person must act.

- **Command:** `sherpa flow next <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{ran, result?, status}`: the step run (null when a person must act first), what it gave, and the flow's status after it
- **Exit:** 3 when a person must act after the step, else as the flow's record

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow |
| `fate` | `"absorbed"` \| `"discarded"` \| `"platform-only"` | no | What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash |
| `reason` | string | no | A platform-only outcome's reason: neutral or platform-quirk |
| `confirm` | boolean | no | When the flow waits because your edit changed since it started: the files as they are now are the edit, and the step runs |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-open"></a>`flow.open`

Opens a change from a diff of a target's code.

- **Command:** `sherpa flow open <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]`
- **Kind:** writes, in the queue
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target whose code was edited |
| `diff` | string | no | The diff, as text |
| `diffFile` | string (path) | no | The diff, as a file |
| `intent` | string | no | The one line the change comes with |
| `blind` | boolean | no | The blind arm of E1: the reader gets the IR and the intent only |
| `ir` | string | no | The IR it backports into, when the lock cannot say |

#### <a id="m-flow-packet"></a>`flow.packet`

The Behavior packet of a change, in words, and its hash.

- **Command:** `sherpa flow packet <CH-n>`
- **Kind:** reads, answered at once
- **Result:** `{text, hash, problems}`
- **Exit:** 1 when the packet is not in words, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |

#### <a id="m-flow-packetText"></a>`flow.packetText`

A packet a flow staged (G1, Behavior, Result), as the person was shown it: its text and its object, kept by hash with the flow (S1-12); after a restart too.

- **Command:** `sherpa flow packet-text <CH-n> <hash>`
- **Kind:** reads, answered at once
- **Result:** `{id, hash, text, object}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow |
| `hash` | string | yes | The packet's hash, as `waiting.packet` gave it |

#### <a id="m-flow-read"></a>`flow.read`

The diff reader reads the change and asks.

- **Command:** `sherpa flow read <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{kept, refused}`: the questions kept, and why others were dropped
- **Exit:** as the change's record after the step: 3 waits for a person, 1 disagrees, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change, CH-n |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-ready"></a>`flow.ready`

G4 on every composition that holds the IR, every decision holds, the base did not move: the Change is done; refused otherwise.

- **Command:** `sherpa flow ready <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{change, g4, count}`
- **Exit:** 0 when the Change is done, else as its record

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-rebase"></a>`flow.rebase`

Takes the new base of a Change that is behind and sends it back to the first decision it lost.

- **Command:** `sherpa flow rebase <CH-n>`
- **Kind:** writes, in the queue
- **Result:** The Change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-resolve"></a>`flow.resolve`

Answers a divergence: the code is right, the intent is, or the platform.

- **Command:** `sherpa flow resolve <CH-n> <Q> code|intent|platform`
- **Kind:** writes, in the queue
- **Result:** The change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `question` | string | yes | The divergence's question |
| `answer` | `"code"` \| `"intent"` \| `"platform"` | yes | Which is right |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-result"></a>`flow.result`

The Result decision: one signature over the packet's hash, then the freeze, the code and every G3 approval it named.

- **Command:** `sherpa flow result <CH-n> <hash> [--fate absorbed|discarded|platform-only] [--reason <text>] [--key <file>]`
- **Kind:** writes, in the queue; long: cancellable, with progress; signs
- **Result:** The Change's record
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `packet` | string | yes | The hash of the Result packet shown |
| `fate` | `"absorbed"` \| `"discarded"` \| `"platform-only"` | no | What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash |
| `reason` | string | no | A platform-only outcome's reason |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-resultPacket"></a>`flow.resultPacket`

The Result packet: everything the Change does after its loop, staged in a copy and told in words, and its hash (0111).

- **Command:** `sherpa flow result-packet <CH-n> [--fate absorbed|discarded|platform-only] [--reason <text>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{text, hash, result, problems}`
- **Exit:** 1 when the packet is not in words, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `fate` | `"absorbed"` \| `"discarded"` \| `"platform-only"` | no | What becomes of the hand code; the engine's choice when absent. Chosen on the `flow.next` that stages the Result packet: once it is staged, `flow.next` runs nothing, and at `flow.approve` another fate than the staged one is another packet, refused by its hash |
| `reason` | string | no | A platform-only outcome's reason: neutral or platform-quirk |

#### <a id="m-flow-revise"></a>`flow.revise`

The reviser revises the draft for the change.

- **Command:** `sherpa flow revise <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{answers, questions, refused, applied, ok}`
- **Exit:** 1 when the revision failed, else as the change's record

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-scenarios"></a>`flow.scenarios`

The scenario writer proposes the change's scenarios; those that discriminate nothing are left out.

- **Command:** `sherpa flow scenarios <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{added, dropped, refused, status}`
- **Exit:** as the change's record after the step: 3 waits for a person, 1 disagrees, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-flow-show"></a>`flow.show`

A change's record, or every change's.

- **Command:** `sherpa flow show [<CH-n>]`
- **Kind:** reads, answered at once
- **Result:** A list of change records
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | no | The change; absent: every one |

#### <a id="m-flow-start"></a>`flow.start`

Starts a flow (0170): A from the specification (create: a new app from an interview or drafts; spec: an intent on a frozen feature, a direct IR edit, or a new feature by an incremental interview), B from a diff of one target's code.

- **Command:** `sherpa flow create <brief> --request <text> · flow create --irs <a,b> · flow spec <intent> --ir <IR> [--key <file>] · flow spec --ir <IR> · flow spec <request> --brief <brief> · flow code <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>] [--branch] [--worktree <dir>]`
- **Kind:** writes, in the queue; signs
- **Result:** The flow's record (the Change underneath)
- **Exit:** 3 when the change waits for a person (an exception packet, an open divergence, a base that moved), 1 when the code disagrees with nothing to ask, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `mode` | `"create"` \| `"spec"` \| `"code"` | no | create, spec, or code (the default, flow B) |
| `brief` | string | no | create: the brief the interview writes; spec with no IR: the brief an incremental interview adds to |
| `request` | string | no | create, or spec with a brief: what the developer asks for, the interview's first turn |
| `irs` | string[] | no | create from drafts, or spec on several drafts: the IR files, by ID |
| `target` | string | no | code: the target whose code was edited |
| `diff` | string | no | code: the diff, as text |
| `diffFile` | string (path) | no | code: the diff, as a file |
| `ir` | string | no | spec: the frozen feature an intent changes, or the draft a person edited; code: the IR it backports into, when the lock cannot say |
| `intent` | string | no | spec on a frozen feature: the intent, recorded and signed at once; code: the one line the Change comes with |
| `blind` | boolean | no | The blind arm of E1 |
| `branch` | boolean | no | Makes the branch change/<CH-n> and works on it |
| `worktree` | string (path) | no | Makes a git worktree there on change/<CH-n>; the flow lives in it, so its later steps go to a server on that folder |
| `id` | string | no | The flow's ID; the next CH-n when absent |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-flow-status"></a>`flow.status`

Where a flow stands: its phase on the shared spine, its step, who must act and on what (`waiting`, with `questions?`), its one next machine step, and the record underneath.

- **Command:** `sherpa flow status <CH-n>`
- **Kind:** reads, answered at once
- **Result:** `{id, mode, flow, entry, phase, step, waiting: {who, what, act, subject?, approve?, packet?, questions?, why?} | null, next, change, behind?, count}`; `change` is the record, as `change.status` gave it
- **Exit:** 3 when a person must act or the flow is behind its base, 1 when it disagrees, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The flow, CH-n |

#### <a id="m-flow-verify"></a>`flow.verify`

Verify: the deterministic checks on the draft block, the judges' findings advise (0113); in Spec mode a pass makes the Change ready.

- **Command:** `sherpa flow verify <CH-n>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{at, hash, ok, blocking, advisory, machineMs}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The Change |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### gate

#### <a id="m-gate-approve"></a>`gate.approve`

Approves the packet a person was shown, signed with their SSH key.

- **Command:** `sherpa gate approve <G1|G2|G3|G5> <artifact> [--target <target>] --packet <hash> [--key <file>]`
- **Kind:** writes, in the queue; long: cancellable, with progress; signs
- **Result:** `{result, approval}`: the gate's result, and the approval's ID or null
- **Exit:** 0 pass, 1 fail, 3 needs a person

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `gate` | `"G1"` \| `"G2"` \| `"G3"` \| `"G5"` | yes | The gate |
| `artifact` | string | yes | The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5 |
| `target` | string | no | The target, for G3: the artifact is then `<IR>@<target>` |
| `packet` | string | yes | The hash of the packet shown, from gate.packet |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-gate-packet"></a>`gate.packet`

What a person approves at a gate, and its hash.

- **Command:** `sherpa gate packet <G1|G2|G3|G5> <artifact> [--target <target>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{result, packet, packetHash, text?}`
- **Exit:** 0 pass, 1 fail, 3 needs a person

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `gate` | `"G1"` \| `"G2"` \| `"G3"` \| `"G5"` | yes | The gate |
| `artifact` | string | yes | The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5 |
| `target` | string | no | The target, for G3: the artifact is then `<IR>@<target>` |

#### <a id="m-gate-run"></a>`gate.run`

Runs a gate.

- **Command:** `sherpa gate run <G1|G2|G3|G4|G5> <artifact> [--target <target>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** The gate's result: `{gate, artifact, status, layers, packet?, approval?}`
- **Exit:** 0 pass, 1 fail, 3 needs a person

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `gate` | `"G1"` \| `"G2"` \| `"G3"` \| `"G4"` \| `"G5"` | yes | The gate |
| `artifact` | string | yes | The brief, the IR, or `<IR>@<target>` for G3; the composition for G4; `<composition>@<target>[:<env>]` for G5 |
| `target` | string | no | The target, for G3: the artifact is then `<IR>@<target>` |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### generate

#### <a id="m-generate-coldProof"></a>`generate.coldProof`

The cold proof: the chosen units written from nothing k times, each on a fresh copy.

- **Command:** `sherpa generate --target <target> --cold --proof [--k <n>] [--units <a,b>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{target, k, chosen, runs, holds, report}`
- **Exit:** 0 when the proof holds, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `k` | integer | no | How many runs per unit, above zero; 3 when absent (the plan's k = 3, decision 0073) |
| `units` | string[] | no | The units; absent: the rule picks |

#### <a id="m-generate-plan"></a>`generate.plan`

What generate would write, per unit.

- **Command:** `sherpa generate --target <target> --plan`
- **Kind:** reads, answered at once
- **Result:** `{root, units, waiting}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |

#### <a id="m-generate-reuse"></a>`generate.reuse`

Takes the files models wrote from another copy of the project, where their lock says so.

- **Command:** `sherpa generate --target <target> --reuse <folder>`
- **Kind:** writes, in the queue
- **Result:** `{taken, skipped}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `from` | string (path) | yes | The other copy |

#### <a id="m-generate-run"></a>`generate.run`

Generates code from the frozen IR files; with cold, every model unit again in a copy, with no cache.

- **Command:** `sherpa generate [<IR>] --target <target> [--cold]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{ok, root, written, irs, waiting}`
- **Exit:** 0 when ok; 3 when an IR waits for a person (a gap, a test defect, an escalation of code people write); else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `ir` | string | no | One IR |
| `cold` | boolean | no | In a copy, every model unit written again, no cache |

### hand

#### <a id="m-hand-adopt"></a>`hand.adopt`

Keeps a person's bytes in a generated file, signed: a seed, or a unit with a reason and an owner.

- **Command:** `sherpa hand adopt <file> --target <target> --rung <seed|unit> [--reason <reason>] [--owner <person>] [--key <file>]`
- **Kind:** writes, in the queue; long: cancellable, with progress; signs
- **Result:** The record of code people write
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `path` | string | yes | The generated file |
| `rung` | `"seed"` \| `"unit"` | yes | The rung |
| `reason` | string | no | Why, for a unit |
| `owner` | string | no | Who owns it |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-hand-cap"></a>`hand.cap`

A person accepts, signed, more units of code people write than limits.personUnits.

- **Command:** `sherpa hand cap <IR> --target <target> [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{ir, target, count, by}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `ir` | string | yes | The IR |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-hand-decide"></a>`hand.decide`

A person's decision on an escalated file, signed.

- **Command:** `sherpa hand decide <file> <keep|accept|adapt> --target <target> [--key <file>]`
- **Kind:** writes, in the queue; long: cancellable, with progress; signs
- **Result:** `{choice, check}`
- **Exit:** 0 when the check after the decision passes, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `path` | string | yes | The generated file |
| `choice` | `"keep"` \| `"accept"` \| `"adapt"` | yes | The decision |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-hand-declare"></a>`hand.declare`

Declares an edit by hand as work in progress.

- **Command:** `sherpa hand declare <file> --target <target> [--note <text>]`
- **Kind:** writes, in the queue
- **Result:** `{path, state}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `path` | string | yes | The generated file |
| `note` | string | no | A note |

#### <a id="m-hand-list"></a>`hand.list`

Every record of code people write, and the counts per target.

- **Command:** `sherpa hand list`
- **Kind:** reads, answered at once
- **Result:** `{records, counts}`
- **Exit:** 0

No parameters.

#### <a id="m-hand-notify"></a>`hand.notify`

Runs notify.command of the person's settings for what happened to code people write.

- **Command:** `sherpa hand notify`
- **Kind:** writes, in the queue
- **Result:** `{command, events, failed}`
- **Exit:** 1 when a notification failed, else 0

No parameters.

### hook

#### <a id="m-hook-install"></a>`hook.install`

Refuses commits of generated code edited by hand.

- **Command:** `sherpa hook install`
- **Kind:** writes, in the queue
- **Result:** `{path}`
- **Exit:** 0

No parameters.

### inbox

#### <a id="m-inbox-list"></a>`inbox.list`

What waits for each person, with due dates.

- **Command:** `sherpa inbox list`
- **Kind:** reads, answered at once
- **Result:** `{entries, questions}`
- **Exit:** 0

No parameters.

#### <a id="m-inbox-notify"></a>`inbox.notify`

Runs notify.command of the person's settings for what was born, due or parked.

- **Command:** `sherpa inbox notify`
- **Kind:** writes, in the queue
- **Result:** `{command, events, failed}`
- **Exit:** 1 when a notification failed, else 0

No parameters.

#### <a id="m-inbox-reopen"></a>`inbox.reopen`

Lets a parked question wait again, signed.

- **Command:** `sherpa inbox reopen <brief|IR> <id> [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{decision, due}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `subject` | string | yes | The brief or IR |
| `question` | string | yes | The question |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

### interview

#### <a id="m-interview-run"></a>`interview.run`

Interviews the developer and writes the brief. With the answers so far, it returns the next question; there is no terminal on the server.

- **Command:** `sherpa interview <brief> [--request <text>] [--answer <text>] [--fixture <file>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{question}` when the interview goes on, or `{brief, diagnostics}` when the brief is written
- **Exit:** 3 a question waits, 1 the brief has findings, else 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `brief` | string | yes | The brief's ID |
| `fixture` | string (path) | no | A file of recorded answers |
| `request` | string | no | What the developer asks for, at the start |
| `answers` | string[] | no | The answers so far, in order |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### ir

#### <a id="m-ir-bump"></a>`ir.bump`

Opens a new version of a frozen IR.

- **Command:** `sherpa ir bump <IR> <patch|minor|major>`
- **Kind:** writes, in the queue
- **Result:** `{version, impact, report}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The frozen IR |
| `level` | `"patch"` \| `"minor"` \| `"major"` | yes | The level |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-ir-check"></a>`ir.check`

The deterministic checks of G2, on every file.

- **Command:** `sherpa ir check`
- **Kind:** reads, answered at once
- **Result:** `{ok, files, diagnostics}`
- **Exit:** 0 when `ok`, else 1

No parameters.

#### <a id="m-ir-edit"></a>`ir.edit`

A person's direct edit of a draft (0170): operations on its elements, applied all or none and recorded as the person's; a frozen IR gets a new version first.

- **Command:** `sherpa ir edit <IR> <operations.yaml>`
- **Kind:** writes, in the queue
- **Result:** `{ir, applied, refused, diagnostics, ok}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The draft |
| `operations` | object[] | yes | `[{op: replace\|add\|remove, at, yaml}]`, as the reviser writes them: `at` a path of IDs and keys, `yaml` the new value |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-ir-freeze"></a>`ir.freeze`

Runs G2 and freezes.

- **Command:** `sherpa ir freeze <IR>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{result, frozen}`: the gate's result, and what was frozen
- **Exit:** 0 pass, 1 fail, 3 needs a person

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The IR |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-ir-graph"></a>`ir.graph`

The projections, as Mermaid.

- **Command:** `sherpa ir graph [<IR>]`
- **Kind:** reads, answered at once
- **Result:** `{ok, graphs, problems}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | no | One IR; absent: every one and their dependencies |

#### <a id="m-ir-link"></a>`ir.link`

Writes interface snapshots and asset hashes.

- **Command:** `sherpa ir link`
- **Kind:** writes, in the queue
- **Result:** `{changed}`
- **Exit:** 0

No parameters.

#### <a id="m-ir-read"></a>`ir.read`

One IR file as an editor opens it: its YAML or its Markdown view, with the version of the file.

- **Command:** `sherpa ir read <IR> [--view yaml|markdown]`
- **Kind:** reads, answered at once
- **Result:** `{id, kind, version, status, path, fileVersion, view, shown, text, frozenVersions}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The IR |
| `view` | `"yaml"` \| `"markdown"` | no | Which text; yaml when absent |

#### <a id="m-ir-refs"></a>`ir.refs`

Where an element of an IR is named: its declaration, its references, the files that require it, the prose.

- **Command:** `sherpa ir refs <IR> <element>`
- **Kind:** reads, answered at once
- **Result:** `{ir, element, declaration, references}`; each reference has `file`, `path`, `line`, `kind` and `frozen`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The IR |
| `element` | string | yes | The element's ID |

#### <a id="m-ir-rename"></a>`ir.rename`

Renames a top-level element of a draft and its references, in its file and in the drafts that require it, by recorded operations.

- **Command:** `sherpa ir rename <IR> <element> <new>`
- **Kind:** writes, in the queue
- **Result:** `{ir, from, to, files, changed, prose, linked}`; refused with `data.rule`: rename/frozen, rename/collision, rename/ambiguous, rename/frozen-dependent, rename/not-element, rename/name, rename/breaks
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The draft |
| `element` | string | yes | The element's ID |
| `to` | string | yes | The new ID |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-ir-replay"></a>`ir.replay`

Applies the recorded operations of the drafts again, with no model, and compares the bytes.

- **Command:** `sherpa ir replay [<IR>]`
- **Kind:** reads, answered at once
- **Result:** `{ok, files}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | no | One IR |

#### <a id="m-ir-revise"></a>`ir.revise`

The reviser answers the open findings of G2.

- **Command:** `sherpa ir revise <IR>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{ok, answers, questions, refused, applied, diagnostics}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The draft |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

#### <a id="m-ir-vectors"></a>`ir.vectors`

The test vectors the core computes.

- **Command:** `sherpa ir vectors <IR>`
- **Kind:** reads, answered at once
- **Result:** The vectors
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The IR |

#### <a id="m-ir-view"></a>`ir.view`

Writes the Markdown views.

- **Command:** `sherpa ir view`
- **Kind:** writes, in the queue
- **Result:** `{ok, written, problems}`
- **Exit:** 0 when `ok`, else 1

No parameters.

#### <a id="m-ir-views"></a>`ir.views`

The accessibility tree the view tests of a feature must read after each step.

- **Command:** `sherpa ir views <IR>`
- **Kind:** reads, answered at once
- **Result:** `{ir, scenarios}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The feature |

#### <a id="m-ir-write"></a>`ir.write`

Generates the IR files from an approved brief.

- **Command:** `sherpa ir write <brief>`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{ok, attempts, files, diagnostics}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `brief` | string | yes | The approved brief |

### library

#### <a id="m-library-surface"></a>`library.surface`

The public surface of a library on a target, as its api.json holds it (M17).

- **Command:** `sherpa library surface <app> --target <t>`
- **Kind:** reads, answered at once
- **Result:** the surface: the modules and their public declarations
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `app` | string | yes | The composition |
| `target` | string | yes | The target |

### lock

#### <a id="m-lock-migrate"></a>`lock.migrate`

Rewrites the generated trees' locks made before M6a.

- **Command:** `sherpa lock migrate [--target <target>]`
- **Kind:** writes, in the queue
- **Result:** `{ok, targets}`
- **Exit:** 0 when `ok`, else 1

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | no | One target |

### metrics

#### <a id="m-metrics"></a>`metrics`

What the pipeline cost and where it stands.

- **Command:** `sherpa metrics [--run <run>]`
- **Kind:** reads, answered at once
- **Result:** The metrics, as `sherpa metrics --json` prints them
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `run` | string | no | Only this run |

### pack

#### <a id="m-pack-install"></a>`pack.install`

Copies a pack of the engine into .sherpa/packs.

- **Command:** `sherpa pack install <target> [--force]`
- **Kind:** writes, in the queue
- **Result:** `{path, files}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `force` | boolean | no | Over a pack already there |

### policy

#### <a id="m-policy-show"></a>`policy.show`

The policy's verdict at each freeze, in shadow: P1–P8 with their evidence.

- **Command:** `sherpa policy show <IR> [--version <v>]`
- **Kind:** reads, answered at once
- **Result:** A list of verdicts
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `ir` | string | yes | The IR |
| `version` | string | no | Only this version |

#### <a id="m-policy-showG3"></a>`policy.showG3`

The policy's verdict on the code of an IR at G3, in shadow, per target.

- **Command:** `sherpa policy show <IR> --gate G3 [--target <target>]`
- **Kind:** reads, answered at once
- **Result:** A list of verdicts
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `ir` | string | yes | The IR |
| `target` | string | no | Only this target |

### question

#### <a id="m-question-close"></a>`question.close`

Closes an open question of a brief (Q-n) or one the reviser asked about an IR, signed; its default without an answer.

- **Command:** `sherpa question close <brief|IR> <id> [--answer <text>] [--convention <text>] [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{decision, convention?}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `brief` | string | yes | The brief or the IR the question is of |
| `question` | string | yes | The question |
| `answer` | string | no | The answer; absent: its default |
| `convention` | string | no | The answer also becomes a convention of the team |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### release

#### <a id="m-release-cut"></a>`release.cut`

A new version of the app's release record, with a new version and the next build number on every target, signed.

- **Command:** `sherpa release cut <app> <version> [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{app, version, build, record}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `app` | string | yes | The composition |
| `version` | string | yes | x.y.z, not below the current release |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-release-propose"></a>`release.propose`

What the next release of a library must at least be, and why; for an app, the owner's choice (M17).

- **Command:** `sherpa release propose [<app>]`
- **Kind:** reads, answered at once
- **Result:** the proposal: the least version and its reasons
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `app` | string | no | The composition; the only one when absent |

#### <a id="m-release-show"></a>`release.show`

The release record's head and history, and why it does not hold, if it does not.

- **Command:** `sherpa release show [<app>]`
- **Kind:** reads, answered at once
- **Result:** `{app, head?, history, problems}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `app` | string | no | The composition; the only one when absent |

### replay

#### <a id="m-replay-run"></a>`replay.run`

What generate would write and call on every target, drift, and the replay of every draft; no model, no tool.

- **Command:** `sherpa replay`
- **Kind:** reads, answered at once
- **Result:** `{ok, targets, drift, provenance}`
- **Exit:** 0 when `ok`, else 1

No parameters.

### rpc

#### <a id="m-rpc-cancel"></a>`rpc.cancel`

Cancels a call: one still in the queue never starts; one that runs stops at its next model call or tool, as a pause.

- **Command:** none: a method of the protocol itself
- **Kind:** reads, answered at once
- **Result:** `{call, state}`: `queued` or `running` when it was cancelled, `done` when it had already ended
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string \| number | no | The request ID of a call this connection made: a string or a number |
| `call` | string | no | The server's ID of a call, as every event names it |

#### <a id="m-rpc-describe"></a>`rpc.describe`

The method table as data: each method with its parameters, result, flags and exit codes; the events; the reserved names.

- **Command:** none: a method of the protocol itself
- **Kind:** reads, answered at once
- **Result:** `{protocol, methods, events, reserved}`
- **Exit:** 0

No parameters.

#### <a id="m-rpc-hello"></a>`rpc.hello`

The first call of every connection: says the protocol the client speaks, and is told the server's.

- **Command:** none: a method of the protocol itself
- **Kind:** reads, answered at once
- **Result:** `{protocol, engine, root, methods, events, reserved, capabilities}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `protocol` | string | yes | The version the client speaks, "1.0" or "1.0.0": its major must be the server's, its minor at most the server's |
| `client` | object | no | Who the client is: `{name, version}`, for the log |
| `events` | string[] | no | The event types this connection wants; absent: every one |

#### <a id="m-rpc-methods"></a>`rpc.methods`

The names of the methods and the event types.

- **Command:** none: a method of the protocol itself
- **Kind:** reads, answered at once
- **Result:** `{methods, events}`
- **Exit:** 0

No parameters.

### scenario

#### <a id="m-scenario-propose"></a>`scenario.propose`

The scenario writer adds scenarios to a draft feature, from the intent.

- **Command:** `sherpa scenario propose <IR> [--intent <text>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{added, runs, refused}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `ir` | string | yes | The draft feature |
| `intent` | string | no | What the scenarios are for |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### status

#### <a id="m-status"></a>`status`

Where the project stands: briefs, IRs, targets, G4 and model cost.

- **Command:** `sherpa status`
- **Kind:** reads, answered at once
- **Result:** `{problems, unapproved?, briefs, irs, targets, g4, models}`; `unapproved` lists frozen versions whose approval has no record (S1-08); `g1`, `g2` and each target's `g3` name only approvals the gates count, and `recorded` (`g3Recorded` by IR) names a record of the same content that does not count
- **Exit:** 0

No parameters.

### target

#### <a id="m-target-check"></a>`target.check`

What G5's record, store floors and local layers would say for a target; builds and signs nothing.

- **Command:** `sherpa target check [<target>] [--app <composition>] [--env <env>] [--online]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{status, targets: [{target, status, diagnostics, missing}]}`
- **Exit:** 0 pass, 1 fail, 3 needs a person

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | no | One target |
| `app` | string | no | The composition; the only one when absent |
| `env` | `"debug"` \| `"release"` | no | The environment; release when absent |
| `online` | boolean | no | Ask the stores too |

#### <a id="m-target-link"></a>`target.link`

Sets settings of a target: identity fields as a new owner-signed version of the release record, the others where their scope says.

- **Command:** `sherpa target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--per-project] [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{written, record?}`: the settings written, and the record's new version when an identity field changed
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `set` | string[] | yes | `<field>[@<env>]=<value>`, one per setting; never a secret, which target.secret records by reference |
| `app` | string | no | The composition; the only one when absent |
| `perProject` | boolean | no | A machine value for this project only |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

#### <a id="m-target-secret"></a>`target.secret`

Records where a secret is: a reference only (keychain:, env:, file:), never its value; typing the value in is the command line's --prompt.

- **Command:** `sherpa target secret <target> <field> (--ref <ref> | --prompt)`
- **Kind:** writes, in the queue
- **Result:** `{field, reference, path}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `field` | string | yes | The secret setting |
| `ref` | string | yes | Where the secret is: keychain:<item>, env:<VARIABLE> or file:<path> |

#### <a id="m-target-show"></a>`target.show`

Every setting the packs declare, by target: value or reference, scope, where it came from.

- **Command:** `sherpa target show [<target>] [--app <composition>] [--env <env>] [--group <g>]`
- **Kind:** reads, answered at once
- **Result:** `{targets: [{target, settings}], problems}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | no | One target |
| `app` | string | no | The composition; the only one when absent |
| `env` | `"debug"` \| `"release"` | no | The environment; release when absent |
| `group` | string | no | One group: build, release or publish |

#### <a id="m-target-unlink"></a>`target.unlink`

Removes settings of a target; identity fields as a new owner-signed version of the release record.

- **Command:** `sherpa target unlink <target> <field>[@<env>] ... [--app <composition>] [--per-project] [--key <file>]`
- **Kind:** writes, in the queue; signs
- **Result:** `{removed, record?}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | yes | The target |
| `fields` | string[] | yes | `<field>[@<env>]`, one per setting |
| `app` | string | no | The composition; the only one when absent |
| `perProject` | boolean | no | A machine value of this project only |
| `key` | string | no | Only when the project signs its acts (`signing: ssh`): the path, on the server's machine, of the private key file that signs, or of the public key of a key ssh-agent holds. Absent: the key of the person's settings; none there is refused. Never the key itself. When the project does not sign, the act records the git author and a key is not used |

### tools

#### <a id="m-tools-ensure"></a>`tools.ensure`

Fetches the tools the packs pin into the person's cache, each checked against its pinned hash; replaces tools.gradle.

- **Command:** `sherpa tools ensure [<target>] [--tool <name>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{tools: [{target, name, path, version, downloaded}]}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `target` | string | no | One target |
| `tool` | string | no | One tool |

#### <a id="m-tools-gradle"></a>`tools.gradle`

Deprecated alias of tools.ensure for the Gradle the Android pack pins, kept for one version.

- **Command:** `sherpa tools gradle [--version <v>]`
- **Kind:** writes, in the queue; long: cancellable, with progress
- **Result:** `{version, path, downloaded}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `version` | string | no | The pinned version; another is refused |

### vectors

#### <a id="m-vectors-write"></a>`vectors.write`

Computes the frozen IR's vectors again with this engine's oracle; reopens G3.

- **Command:** `sherpa vectors write <IR>`
- **Kind:** writes, in the queue
- **Result:** `{ir, file, changed, records}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The frozen IR |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### walks

#### <a id="m-walks-write"></a>`walks.write`

Computes the frozen feature's random walks again with this engine's oracle; reopens G3.

- **Command:** `sherpa walks write <IR>`
- **Kind:** writes, in the queue
- **Result:** `{ir, file, changed, records}`
- **Exit:** 0

| Parameter | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | The frozen feature |
| `base` | string | no | The version of the artifact the client last read (`sha256:…`); the call is refused with -32001 when it is not the live one |

### workspace

#### <a id="m-workspace-state"></a>`workspace.state`

Everything an IDE's tree views show: briefs, IRs with the versions of their files, the last run of each gate, findings, approvals, changes, the inbox and code people write.

- **Command:** `sherpa workspace`
- **Kind:** reads, answered at once
- **Result:** `{root, version, briefs, irs, gates, findings, approvals, changes, inbox, hand, targets, g4, models}`; `version` changes when a file the server watches changes; each of `approvals` says whether it `counts` as the gates count it
- **Exit:** 0

No parameters.
<!-- /generated:methods -->
