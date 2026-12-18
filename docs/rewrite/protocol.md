# Protocol reference

> Generated from the method table of `crates/sherpa-protocol` (FS-PROTO-41). Do not edit: `cargo xtask protocol` writes it and `cargo xtask ci` checks it.

Protocol version 1.0.0. 93 methods.

## Methods

| Method | Kind | Command |
|---|---|---|
| `rpc.hello` | R | — |
| `rpc.describe` | R | — |
| `rpc.since` | R | — |
| `rpc.cancel` | R | — |
| `init` | W | `sherpa init` |
| `workspace.state` | R | `sherpa workspace state` |
| `check` | R L | `sherpa check` |
| `gc.plan` | R | `sherpa gc plan` |
| `gc` | W | `sherpa gc` |
| `records.normalize` | W | `sherpa records normalize` |
| `hook.install` | W | `sherpa hook install` |
| `brief.read` | R | `sherpa brief read` |
| `brief.answer` | W A | `sherpa brief answer` |
| `flow.start` | W A | `sherpa flow start` |
| `flow.status` | R | `sherpa flow status` |
| `flow.show` | R | `sherpa flow show` |
| `flow.cost` | R | `sherpa flow cost` |
| `flow.packetText` | R | `sherpa flow packet-text` |
| `flow.briefDiff` | R | `sherpa flow brief-diff` |
| `flow.preview` | R | `sherpa flow preview` |
| `flow.next` | W L | `sherpa flow next` |
| `flow.answer` | W A | `sherpa flow answer` |
| `flow.review` | W A | `sherpa flow review` |
| `flow.ready` | W A | `sherpa flow ready` |
| `flow.propose` | W A | `sherpa flow propose` |
| `flow.accept` | W A | `sherpa flow accept` |
| `flow.amend` | W A | `sherpa flow amend` |
| `flow.intent` | W A | `sherpa flow intent` |
| `flow.confirm` | W A | `sherpa flow confirm` |
| `flow.acceptScenarios` | W A | `sherpa flow accept-scenarios` |
| `flow.greenLight` | W A | `sherpa flow green-light` |
| `flow.decide` | W A | `sherpa flow decide` |
| `flow.resume` | W A | `sherpa flow resume` |
| `flow.rebase` | W A | `sherpa flow rebase` |
| `inbox.list` | R | `sherpa inbox list` |
| `inbox.notify` | W | `sherpa inbox notify` |
| `gate.results` | R | `sherpa gate results` |
| `verdict.read` | R | `sherpa verdict read` |
| `gate.run` | W L | `sherpa gate run` |
| `gate.approve` | W A | `sherpa gate approve` |
| `finding.decide` | W A | `sherpa finding decide` |
| `ir.read` | R | `sherpa ir read` |
| `ir.refs` | R | `sherpa ir refs` |
| `ir.vectors` | R | `sherpa ir vectors` |
| `ir.views` | R | `sherpa ir views` |
| `trace.matrix` | R | `sherpa trace matrix` |
| `ir.check` | R L | `sherpa ir check` |
| `ir.replay` | R L | `sherpa ir replay` |
| `ir.outline` | R | `sherpa ir outline` |
| `ir.diagrams` | R | `sherpa ir diagrams` |
| `ir.diagram` | R | `sherpa ir diagram` |
| `ir.diagramText` | R | `sherpa ir diagram-text` |
| `ir.storyboard` | R | `sherpa ir storyboard` |
| `diagram.positions` | R | `sherpa diagram positions` |
| `diagram.layout` | W B | `sherpa diagram layout` |
| `vectors.write` | W | `sherpa vectors write` |
| `walks.write` | W | `sherpa walks write` |
| `generate` | W L | `sherpa generate` |
| `generate.cold` | W L | `sherpa generate cold` |
| `generate.coldProof` | W L | `sherpa generate cold-proof` |
| `generate.reuse` | W | `sherpa generate reuse` |
| `drift.restore` | W | `sherpa drift restore` |
| `generate.plan` | R | `sherpa generate plan` |
| `drift` | R | `sherpa drift` |
| `hand.list` | R | `sherpa hand list` |
| `file.read` | R | `sherpa file read` |
| `file.provenance` | R | `sherpa file provenance` |
| `file.engine` | R | `sherpa file engine` |
| `replay` | R L | `sherpa replay` |
| `pack.list` | R | `sherpa pack list` |
| `pack.check` | R | `sherpa pack check` |
| `library.surface` | R | `sherpa library surface` |
| `pack.install` | W | `sherpa pack install` |
| `target.show` | R | `sherpa target show` |
| `release.show` | R | `sherpa release show` |
| `release.packetText` | R | `sherpa release packet-text` |
| `delivery.show` | R | `sherpa delivery show` |
| `approvers.list` | R | `sherpa approvers list` |
| `target.link` | W A B | `sherpa target link` |
| `target.unlink` | W A B | `sherpa target unlink` |
| `target.secret` | W | `sherpa target secret` |
| `approvers.simulate` | W | `sherpa approvers simulate` |
| `approvers.trust` | W | `sherpa approvers trust` |
| `target.check` | W L | `sherpa target check` |
| `run` | W L | `sherpa run` |
| `release.cut` | W A | `sherpa release cut` |
| `approvers.sign` | W A | `sherpa approvers sign` |
| `eval.check` | R | `sherpa eval check` |
| `eval.calibration` | R | `sherpa eval calibration` |
| `eval.run` | W L | `sherpa eval run` |
| `eval.canary` | W L | `sherpa eval canary` |
| `eval.stability` | W L | `sherpa eval stability` |
| `eval.accept` | W A | `sherpa eval accept` |

### `rpc.hello`

Agrees the protocol version; the first call on every connection.

- **Kind:** read (`R`)
- **Result:** the protocol and engine versions, the root, the epoch and last seq, the table's hash
- **Exits:** 0, 2
- **Defined by:** FS-PROTO-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `protocol` | string | yes | no | The protocol version the client speaks. |
| `client` | json | yes | no | The client's name and version. |
| `events` | string-list | no | no | The event types to receive; all when omitted. |
| `table` | hash | no | no | The hash of the client's method table. |

### `rpc.describe`

Gives the method table, the events and the errors.

- **Kind:** read (`R`)
- **Result:** the method table as data
- **Exits:** 0, 2
- **Defined by:** FS-PROTO-21

### `rpc.since`

Replays the events after a seq, then the live ones.

- **Kind:** read (`R`)
- **Result:** `gap`, and the kept events after `seq` on this connection
- **Exits:** 0, 2
- **Defined by:** FS-PROTO-27

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `epoch` | string | yes | no | The epoch of the client's last event. |
| `seq` | count | yes | no | The seq of the client's last event. |

### `rpc.cancel`

Cancels a queued or running call.

- **Kind:** read (`R`)
- **Result:** the call and the state it had
- **Exits:** 0, 2
- **Defined by:** FS-PROTO-09

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `request` | json | no | no | A request of this connection, by its ID. |
| `call` | string | no | no | Any call, by the server's call ID. |

### `init`

Creates a project's records in the current folder.

- **Kind:** write (`W`)
- **Command:** `sherpa init`
- **Result:** the files written
- **Exits:** 0, 2, 5
- **Defined by:** FS-REC-02

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `workspace.state`

Reads the project's whole state at once.

- **Kind:** read (`R`)
- **Command:** `sherpa workspace state`
- **Result:** the whole picture: briefs, IR files, flows, inbox count, targets, gates
- **Exits:** 0, 1
- **Defined by:** FS-PROTO-34

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `check`

Runs every check of the project.

- **Kind:** read (`R L`); long
- **Command:** `sherpa check`
- **Result:** the diagnostics, sorted by file, position and rule
- **Exits:** 0, 1
- **Defined by:** FS-PROTO-35

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `gc.plan`

Lists the machine files past their limits.

- **Kind:** read (`R`)
- **Command:** `sherpa gc plan`
- **Result:** what `gc` would remove, with sizes, ages and limits
- **Exits:** 0, 1
- **Defined by:** FS-REC-19

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `gc`

Removes the machine files past their limits.

- **Kind:** write (`W`)
- **Command:** `sherpa gc`
- **Result:** the paths removed and the bytes freed
- **Exits:** 0, 1, 4
- **Defined by:** FS-REC-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `records.normalize`

Rewrites committed records in canonical layout.

- **Kind:** write (`W`)
- **Command:** `sherpa records normalize`
- **Result:** the paths rewritten or removed
- **Exits:** 0, 1, 4
- **Defined by:** FS-PROTO-40

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `paths` | string-list | no | no | Only these records; every record when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `hook.install`

Installs the commit hook that guards generated code.

- **Kind:** write (`W`)
- **Command:** `sherpa hook install`
- **Result:** the hook written
- **Exits:** 0, 1, 4
- **Defined by:** FS-GEN-19

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `brief.read`

Reads a brief and its chain of links.

- **Kind:** read (`R`)
- **Command:** `sherpa brief read`
- **Result:** the brief's text, its version and its chain
- **Exits:** 0, 2
- **Defined by:** FS-PROTO-36

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `brief` | string | yes | yes | The brief's name. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `brief.answer`

Answers a brief's open question outside a flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa brief answer`
- **Result:** the decision appended
- **Exits:** 0, 2, 4, 5
- **Defined by:** FS-PROTO-38

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `brief` | string | yes | yes | The brief's name. |
| `question` | string | yes | yes | The open question, `Q-n`. |
| `answer` | string | yes | no | The person's words. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `flow.start`

Starts a flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow start`
- **Result:** the new flow's ID and status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-01

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `kind` | one of create\|spec\|code | no | no | The kind of flow. |
| `brief` | string | no | no | The brief (create, feature). |
| `request` | string | no | no | The person's request (create, feature). |
| `ir` | string | no | no | The frozen IR file (intent, refactor). |
| `intent` | string | no | no | The person's intent (intent). |
| `element` | string | no | no | The element to rename (refactor). |
| `to` | string | no | no | The element's new name (refactor). |
| `derived` | string-list | no | no | The derived names the person ticked (refactor). |
| `asset` | path | no | no | The asset a person changed (asset). |
| `target` | string | no | no | The target (diff, unit). |
| `diff` | string | no | no | The unified diff of generated code (diff). |
| `path` | path | no | no | The person unit's path (unit). |
| `branch` | boolean | no | no | Starts a branch `flow/<id>` in git. |
| `worktree` | path | no | no | A code flow lives in a git worktree at this folder, on `flow/<id>` from `HEAD`. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.status`

Says where a flow stands and what it waits for.

- **Kind:** read (`R`)
- **Command:** `sherpa flow status`
- **Result:** the flow's status
- **Exits:** 0, 1, 2
- **Defined by:** FS-FLOW-07

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |

### `flow.show`

Reads a flow's record.

- **Kind:** read (`R`)
- **Command:** `sherpa flow show`
- **Result:** the flow record as data and its packets by hash
- **Exits:** 0, 1, 2
- **Defined by:** FS-PROTO-36

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |

### `flow.cost`

Says what a flow cost its people.

- **Kind:** read (`R`)
- **Command:** `sherpa flow cost`
- **Result:** the people's counts of the flow
- **Exits:** 0, 1, 2
- **Defined by:** FS-FLOW-70

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |

### `flow.packetText`

Reads the text of a flow's packet.

- **Kind:** read (`R`)
- **Command:** `sherpa flow packet-text`
- **Result:** the exact text of a packet kept by hash
- **Exits:** 0, 1, 2
- **Defined by:** FS-GATE-48

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |

### `flow.briefDiff`

Shows what a flow changed in its brief.

- **Kind:** read (`R`)
- **Command:** `sherpa flow brief-diff`
- **Result:** the brief's changes since the flow started
- **Exits:** 0, 1, 2
- **Defined by:** FS-BRIEF-41

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |

### `flow.preview`

Previews a rename before it starts.

- **Kind:** read (`R`)
- **Command:** `sherpa flow preview`
- **Result:** the rename's preview: references, derived names, node IDs
- **Exits:** 0, 2, 5
- **Defined by:** FS-FLOW-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `ir` | string | yes | no | The frozen IR file. |
| `element` | string | yes | no | The element to rename. |
| `to` | string | yes | no | Its new name. |

### `flow.next`

Runs one machine step of a flow.

- **Kind:** write (`W L`); long
- **Command:** `sherpa flow next`
- **Result:** the flow's status
- **Exits:** 0, 1, 2, 3, 4, 5
- **Defined by:** FS-FLOW-09

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |

### `flow.answer`

Answers a question of a flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow answer`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-12

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `question` | string | no | no | The question; the first waiting when omitted. |
| `text` | string | yes | no | The answer: an option, or the person's words. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.review`

Asks for the review of the brief's open phase.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow review`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-BRIEF-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.ready`

Closes a phase of the brief.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow ready`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-BRIEF-22

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `phase` | one of functional\|architecture | yes | no | The phase the person closes. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `then` | one of interview\|propose\|unchanged | no | no | What follows a functional link. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.propose`

Asks the engine to propose the rest of a phase.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow propose`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-BRIEF-30

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.accept`

Accepts proposals of a packet.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow accept`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-BRIEF-31

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `all` | boolean | no | no | Accepts every proposal not named otherwise. |
| `named` | string-list | no | no | The proposals accepted by name. |
| `change` | json | no | no | Proposals changed: `[{proposal, text}]`. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.amend`

Amends the brief of a flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow amend`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-16

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `text` | string | yes | no | The amendment, in the person's words. |
| `about` | string-list | no | no | The brief entries it is about. |
| `packet` | hash | no | no | The packet the person saw. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.intent`

Gives the intent of a change.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow intent`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-18

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `text` | string | yes | no | The intent, in the person's words. |
| `neutral` | boolean | no | no | The change keeps behaviour as it is. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.confirm`

Confirms the scenarios of an intent.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow confirm`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-18

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.acceptScenarios`

Accepts proposed scenarios for survivors.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow accept-scenarios`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-24

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `ir` | string | yes | no | The IR file the proposals are for. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `accept` | string-list | no | no | The proposals accepted; `all` for every one. |
| `equivalent` | json | no | no | Survivors declared equivalent: `[{mutant, reason}]`. |
| `change` | string | no | no | A change asked for, in the person's words. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.greenLight`

Gives the one green light of a flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow green-light`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-31

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.decide`

Continues, parks or closes a flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow decide`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-53

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `choice` | one of continue\|park\|close | yes | no | What becomes of the flow. |
| `packet` | hash | no | no | The packet the person saw. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.resume`

Resumes a parked flow.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow resume`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-54

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `flow.rebase`

Moves a flow onto the project's new base.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa flow rebase`
- **Result:** what the act recorded, and the flow's status
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-FLOW-56

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | flow-id | yes | yes | The flow. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `inbox.list`

Lists the questions waiting for people.

- **Kind:** read (`R`)
- **Command:** `sherpa inbox list`
- **Result:** every open question, grouped by subject, with its flow and age
- **Exits:** 0, 1
- **Defined by:** FS-FLOW-68

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `inbox.notify`

Runs the notify command for new and overdue questions.

- **Kind:** write (`W`)
- **Command:** `sherpa inbox notify`
- **Result:** what was notified
- **Exits:** 0, 1, 4
- **Defined by:** FS-FLOW-69

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `gate.results`

Reads the gates' results.

- **Kind:** read (`R`)
- **Command:** `sherpa gate results`
- **Result:** each gate's last result per subject
- **Exits:** 0, 1, 2
- **Defined by:** FS-GATE-05

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `gate` | one of G1\|G2\|G3\|G4\|G5 | no | no | One gate; every gate when omitted. |
| `subject` | string | no | no | One subject; every subject when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `verdict.read`

Reads a gate's verdict records on a subject.

- **Kind:** read (`R`)
- **Command:** `sherpa verdict read`
- **Result:** the verdict records, newest first
- **Exits:** 0, 1, 2
- **Defined by:** FS-PROTO-37

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `gate` | one of G1\|G2\|G3\|G4\|G5 | yes | no | The gate. |
| `subject` | string | yes | no | The subject. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `gate.run`

Runs a gate.

- **Kind:** write (`W L`); long
- **Command:** `sherpa gate run`
- **Result:** the gate's result
- **Exits:** 0, 1, 2, 3, 4, 5
- **Defined by:** FS-GATE-05

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `gate` | one of G1\|G2\|G3\|G4\|G5 | yes | no | The gate. |
| `subject` | string | no | no | One subject; every subject when omitted. |
| `target` | string | no | no | One target; every target when omitted. |
| `online` | boolean | no | no | G5: run the `online` layer too. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `gate.approve`

Approves a G5 packet.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa gate approve`
- **Result:** the release approval recorded
- **Exits:** 0, 2, 4, 5
- **Defined by:** FS-REL-42

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `gate` | one of G1\|G2\|G3\|G4\|G5 | yes | yes | The gate (G5 only). |
| `subject` | string | yes | yes | The artifact, `<composition>@<target>[:<env>]`. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `finding.decide`

Decides a finding or a gate's question.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa finding decide`
- **Result:** the decision recorded
- **Exits:** 0, 2, 3, 4, 5
- **Defined by:** FS-GATE-14

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | yes | no | The flow the finding belongs to. |
| `finding` | string | yes | yes | The finding or question. |
| `chose` | string | yes | no | The option chosen. |
| `reason` | string | no | no | Why, in the person's words. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |

### `ir.read`

Reads an IR file.

- **Kind:** read (`R`)
- **Command:** `sherpa ir read`
- **Result:** the file's text or view, its status, version and file version
- **Exits:** 0, 1, 2
- **Defined by:** FS-PROTO-36

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `view` | one of yaml\|markdown | no | no | The YAML text (default) or the Markdown view. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.refs`

Lists the references to an element.

- **Kind:** read (`R`)
- **Command:** `sherpa ir refs`
- **Result:** every reference to the element
- **Exits:** 0, 1, 2
- **Defined by:** FS-IR-68

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `ir` | string | yes | yes | The IR file. |
| `element` | string | yes | yes | The element. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.vectors`

Reads the test vectors of a feature.

- **Kind:** read (`R`)
- **Command:** `sherpa ir vectors`
- **Result:** the stored test vectors of the file
- **Exits:** 0, 1, 2
- **Defined by:** FS-SEM-38

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.views`

Reads the view trees a feature's scenarios reach.

- **Kind:** read (`R`)
- **Command:** `sherpa ir views`
- **Result:** the view trees of the file's scenarios
- **Exits:** 0, 1, 2
- **Defined by:** FS-SEM-43

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `trace.matrix`

Reads the trace matrix.

- **Kind:** read (`R`)
- **Command:** `sherpa trace matrix`
- **Result:** the trace matrix: entries, elements, scenarios, units
- **Exits:** 0, 1
- **Defined by:** FS-PROTO-37

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `brief` | string | no | no | One brief; every brief when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.check`

Checks the IR files.

- **Kind:** read (`R L`); long
- **Command:** `sherpa ir check`
- **Result:** the diagnostics
- **Exits:** 0, 1
- **Defined by:** FS-IR-83

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | no | no | One IR file; every file when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.replay`

Replays the IR's operation logs.

- **Kind:** read (`R L`); long
- **Command:** `sherpa ir replay`
- **Result:** the diagnostics of replaying every operation log
- **Exits:** 0, 1
- **Defined by:** FS-IR-76

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.outline`

Reads the outline of an IR file.

- **Kind:** read (`R`)
- **Command:** `sherpa ir outline`
- **Result:** the file's tree of elements
- **Exits:** 0, 1, 2
- **Defined by:** FS-UML-25

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.diagrams`

Lists the diagrams.

- **Kind:** read (`R`)
- **Command:** `sherpa ir diagrams`
- **Result:** the diagrams' IDs, kinds, titles and hashes, and the files that do not load
- **Exits:** 0, 1, 2
- **Defined by:** FS-UML-19

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | no | no | One IR file or brief; every subject when omitted. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.diagram`

Reads one diagram.

- **Kind:** read (`R`)
- **Command:** `sherpa ir diagram`
- **Result:** the diagram, or `unchanged`
- **Exits:** 0, 1, 2
- **Defined by:** FS-UML-19

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `diagram` | string | yes | yes | The diagram's ID. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `known` | hash | no | no | The hash the client holds; answered `unchanged` when equal. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.diagramText`

Exports a diagram as PlantUML or Mermaid.

- **Kind:** read (`R`)
- **Command:** `sherpa ir diagram-text`
- **Result:** the diagram's text and what the format lost
- **Exits:** 0, 1, 2
- **Defined by:** FS-UML-18

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `diagram` | string | yes | yes | The diagram's ID. |
| `format` | one of plantuml\|mermaid | yes | no | The text format. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `ir.storyboard`

Reads a storyboard.

- **Kind:** read (`R`)
- **Command:** `sherpa ir storyboard`
- **Result:** the frames and routes of a feature or composition
- **Exits:** 0, 1, 2
- **Defined by:** FS-UML-26

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `version` | string | no | no | A frozen version, read from its copy. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `diagram.positions`

Reads the positions a person gave to a diagram's nodes.

- **Kind:** read (`R`)
- **Command:** `sherpa diagram positions`
- **Result:** the positions kept for the diagram, and the orphans
- **Exits:** 0, 1, 2
- **Defined by:** FS-UML-29

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `diagram` | string | yes | yes | The diagram's ID. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `diagram.layout`

Keeps positions of a diagram's nodes.

- **Kind:** write (`W B`); takes `base`
- **Command:** `sherpa diagram layout`
- **Result:** the layout file's new version
- **Exits:** 0, 2, 4, 5
- **Defined by:** FS-UML-30

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `diagram` | string | yes | yes | The diagram's ID. |
| `positions` | json | yes | no | The positions: `{<node ID>: {x, y}}`; null removes one. |
| `base` | hash | no | no | The version of the file as the client read it. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `vectors.write`

Writes the test vectors of a feature.

- **Kind:** write (`W`)
- **Command:** `sherpa vectors write`
- **Result:** the vectors written
- **Exits:** 0, 1, 2, 4
- **Defined by:** FS-SEM-41

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `walks.write`

Writes the walks of a feature.

- **Kind:** write (`W`)
- **Command:** `sherpa walks write`
- **Result:** the walks written
- **Exits:** 0, 1, 2, 4
- **Defined by:** FS-SEM-41

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `id` | string | yes | yes | The IR file's ID. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `generate`

Generates the code of the targets.

- **Kind:** write (`W L`); long
- **Command:** `sherpa generate`
- **Result:** the units written and the gates' results
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-GEN-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `generate.cold`

Generates a target's code with no cache.

- **Kind:** write (`W L`); long
- **Command:** `sherpa generate cold`
- **Result:** the units written from nothing
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-GEN-39

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `generate.coldProof`

Proves a cold generation reproduces the tree.

- **Kind:** write (`W L`); long
- **Command:** `sherpa generate cold-proof`
- **Result:** the proof that a cold generation equals the tree
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-GEN-40

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `k` | count | no | no | The runs; 3 when omitted. |
| `n` | count | no | no | The units chosen; 3 when omitted. |
| `units` | string-list | no | no | The units to prove, instead of a choice. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `generate.reuse`

Writes the cached units of a target again.

- **Kind:** write (`W`)
- **Command:** `sherpa generate reuse`
- **Result:** the units taken from the cache
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-GEN-21

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `from` | string | yes | no | The folder of the other project whose generated tree is read. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `drift.restore`

Restores generated files edited by hand.

- **Kind:** write (`W`)
- **Command:** `sherpa drift restore`
- **Result:** the files restored
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-GEN-17

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `path` | path | no | no | One file; every drifted file when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `generate.plan`

Plans a generation.

- **Kind:** read (`R`)
- **Command:** `sherpa generate plan`
- **Result:** the units the next generation would write
- **Exits:** 0, 1, 2
- **Defined by:** FS-GEN-12

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `drift`

Finds generated files edited by hand.

- **Kind:** read (`R`)
- **Command:** `sherpa drift`
- **Result:** the generated files that differ from what the engine wrote
- **Exits:** 0, 1, 2
- **Defined by:** FS-GEN-17

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `hand.list`

Lists the code people keep.

- **Kind:** read (`R`)
- **Command:** `sherpa hand list`
- **Result:** the code people keep, with its fates
- **Exits:** 0, 1, 2
- **Defined by:** FS-FLOW-47

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `file.read`

Reads a file of the project.

- **Kind:** read (`R`)
- **Command:** `sherpa file read`
- **Result:** the file's text or base64 bytes, and its version
- **Exits:** 0, 1, 2
- **Defined by:** FS-PROTO-36

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `path` | path | yes | yes | A path relative to the project's root. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `file.provenance`

Says where a generated file comes from.

- **Kind:** read (`R`)
- **Command:** `sherpa file provenance`
- **Result:** the lock entry of a generated file, or `unknown`
- **Exits:** 0, 1, 2
- **Defined by:** FS-PROTO-36

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `path` | path | yes | yes | A path relative to the project's root. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `file.engine`

Reads what the engine would write for a generated file.

- **Kind:** read (`R`)
- **Command:** `sherpa file engine`
- **Result:** the bytes the engine would write, or `unknown`
- **Exits:** 0, 1, 2
- **Defined by:** FS-PROTO-36

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `path` | path | yes | yes | A path relative to the project's root. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `replay`

Replays generation from the cache.

- **Kind:** read (`R L`); long
- **Command:** `sherpa replay`
- **Result:** the units whose replay differs
- **Exits:** 0, 1, 2
- **Defined by:** FS-GEN-42

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `pack.list`

Lists the installed packs.

- **Kind:** read (`R`)
- **Command:** `sherpa pack list`
- **Result:** the installed packs with their versions
- **Exits:** 0, 1
- **Defined by:** FS-PACK-02

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `pack.check`

Checks a pack.

- **Kind:** read (`R`)
- **Command:** `sherpa pack check`
- **Result:** the pack's diagnostics
- **Exits:** 0, 1, 2
- **Defined by:** FS-PACK-03

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `pack` | string | yes | yes | The pack's target or folder. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `library.surface`

Reads a library's public surface.

- **Kind:** read (`R`)
- **Command:** `sherpa library surface`
- **Result:** the public surface of a library target
- **Exits:** 0, 1, 2
- **Defined by:** FS-REL-32

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `app` | string | yes | yes | The composition. |
| `target` | string | yes | yes | The target. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `pack.install`

Installs a pack.

- **Kind:** write (`W`)
- **Command:** `sherpa pack install`
- **Result:** the pack installed
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-PACK-02

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `force` | boolean | no | no | Replaces an installed copy whole. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `target.show`

Reads the targets.

- **Kind:** read (`R`)
- **Command:** `sherpa target show`
- **Result:** the targets' settings, secrets by reference only
- **Exits:** 0, 1, 2
- **Defined by:** FS-REL-08

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `app` | string | no | no | The app; the project's only app when omitted. |
| `env` | one of debug\|release | no | no | The environment; `release` when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `release.show`

Reads the release record.

- **Kind:** read (`R`)
- **Command:** `sherpa release show`
- **Result:** the release record and its facts
- **Exits:** 0, 1, 2
- **Defined by:** FS-REL-26

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `app` | string | no | no | The app; the project's only app when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `release.packetText`

Reads the text of a G5 packet.

- **Kind:** read (`R`)
- **Command:** `sherpa release packet-text`
- **Result:** the exact text of a G5 packet
- **Exits:** 0, 1, 2
- **Defined by:** FS-REL-41

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `app` | string | no | no | The app; the project's only app when omitted. |
| `packet` | hash | yes | no | The hash of the packet the person saw. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `delivery.show`

Reads how an app is delivered.

- **Kind:** read (`R`)
- **Command:** `sherpa delivery show`
- **Result:** the delivery settings and their checks
- **Exits:** 0, 1, 2
- **Defined by:** FS-REL-31

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `app` | string | no | no | The app; the project's only app when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `approvers.list`

Lists the release approvers.

- **Kind:** read (`R`)
- **Command:** `sherpa approvers list`
- **Result:** the approvers and their keys
- **Exits:** 0, 1
- **Defined by:** FS-REL-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `target.link`

Links a target to an app.

- **Kind:** write (`W A B`); an act; takes `base`
- **Command:** `sherpa target link`
- **Result:** the target linked
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-REL-08

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `set` | json | yes | no | The values: `[{field, env?, value}]`; never a secret's value. |
| `app` | string | no | no | The app; the project's only app when omitted. |
| `machine` | boolean | no | no | Machine values go to `machine.yaml`, for every project. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `base` | hash | no | no | The version of the file as the client read it. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `target.unlink`

Unlinks a target from an app.

- **Kind:** write (`W A B`); an act; takes `base`
- **Command:** `sherpa target unlink`
- **Result:** the target unlinked
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-REL-25

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `fields` | string-list | yes | no | The fields removed (`field` or `field@env`). |
| `app` | string | no | no | The app; the project's only app when omitted. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `base` | hash | no | no | The version of the file as the client read it. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `target.secret`

Records where a target's secret is kept.

- **Kind:** write (`W`)
- **Command:** `sherpa target secret`
- **Result:** the secret reference recorded
- **Exits:** 0, 1, 2, 3, 4, 5
- **Defined by:** FS-REL-12

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `field` | string | yes | yes | The secret's field. |
| `ref` | string | no | no | Where the secret's value is kept, never the value. |
| `prompt` | boolean | no | no | Reads the value from the terminal without echo into the credential store (command line only). |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `approvers.simulate`

Sets up simulated approvers in a copy.

- **Kind:** write (`W`)
- **Command:** `sherpa approvers simulate`
- **Result:** the simulated approvers
- **Exits:** 0, 1, 4, 5
- **Defined by:** FS-REL-22

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `approvers.trust`

Trusts the root of an approvers chain.

- **Kind:** write (`W`)
- **Command:** `sherpa approvers trust`
- **Result:** the root trusted
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-REL-21

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `root` | hash | yes | yes | The SHA-256 of the chain's first version, as shown to the person. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `target.check`

Checks a target's settings and tools.

- **Kind:** write (`W L`); long
- **Command:** `sherpa target check`
- **Result:** the target's checks
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-REL-43

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | no | no | One target; every target when omitted. |
| `app` | string | no | no | The app; the project's only app when omitted. |
| `env` | one of debug\|release | no | no | The environment; `release` when omitted. |
| `online` | boolean | no | no | Run the `online` checks too. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `run`

Builds and runs the app on a target.

- **Kind:** write (`W L`); long
- **Command:** `sherpa run`
- **Result:** the app's run
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-REL-45

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `target` | string | yes | yes | The target. |
| `app` | string | no | no | The app; the project's only app when omitted. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `release.cut`

Cuts a release.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa release cut`
- **Result:** the release cut
- **Exits:** 0, 1, 2, 3, 4, 5
- **Defined by:** FS-REL-26

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `app` | string | yes | yes | The composition. |
| `version` | string | no | yes | The release's version; without it the head is shown and nothing is cut. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `approvers.sign`

Writes the next version of the approvers chain.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa approvers sign`
- **Result:** the chain's next version
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-REL-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `add` | json | no | no | People added: `[{id, name, key}]`, `key` the path of a public key file. |
| `remove` | string-list | no | no | The IDs of the people removed. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `eval.check`

Checks the evaluation suite.

- **Kind:** read (`R`)
- **Command:** `sherpa eval check`
- **Result:** the suite's diagnostics
- **Exits:** 0, 1
- **Defined by:** FS-EVAL-01

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `eval.calibration`

Reads the judges' calibration.

- **Kind:** read (`R`)
- **Command:** `sherpa eval calibration`
- **Result:** the judges' calibration
- **Exits:** 0, 1
- **Defined by:** FS-EVAL-30

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `eval.run`

Runs the evaluation suite.

- **Kind:** write (`W L`); long
- **Command:** `sherpa eval run`
- **Result:** the run's report
- **Exits:** 0, 1, 2, 4, 5
- **Defined by:** FS-EVAL-10

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `case` | string-list | no | no | Only these cases; every case when omitted. |
| `role` | string | no | no | Only this role's cases. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `eval.canary`

Runs the canary cases.

- **Kind:** write (`W L`); long
- **Command:** `sherpa eval canary`
- **Result:** the canary's report
- **Exits:** 0, 1, 4, 5
- **Defined by:** FS-EVAL-20

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `eval.stability`

Measures the stability of the judges.

- **Kind:** write (`W L`); long
- **Command:** `sherpa eval stability`
- **Result:** the stability report
- **Exits:** 0, 1, 4, 5
- **Defined by:** FS-EVAL-25

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

### `eval.accept`

Accepts an evaluation run as the new baseline.

- **Kind:** write (`W A`); an act
- **Command:** `sherpa eval accept`
- **Result:** the acceptance recorded
- **Exits:** 0, 2, 4, 5
- **Defined by:** FS-EVAL-15

| Parameter | Type | Required | Operand | What |
|---|---|---|---|---|
| `run` | string | yes | yes | The run accepted. |
| `key` | key-path | no | no | The path of the signing key, when the project signs. |
| `flow` | flow-id | no | no | Runs the call on the worktree where this flow lives. |

## Events

| Type | Members |
|---|---|
| `flow` | `flow`, `title`, `kind`, `entry`, `state`, `phase`, `step`, `waiting`, `worktree?` |
| `stage` | `call`, `method`, `phase`, `exit?`, `flow?`, `request?` |
| `progress` | `call`, `method`, `flow?`, `step`, `done?`, `of?` |
| `finding` | `gate`, `subject`, `id`, `key`, `severity`, `status` |
| `approval` | `kind`, `id`, `flow?`, `artifact?`, `by` |
| `waiting` | `call`, `method`, `flow?`, `act`, `subject`, `questions` |
| `workspace` | `changed`, `by` |
| `inbox` | `born`, `closed` |
| `release` | `call?`, `method?`, `target?`, `app?`, `exit?`, `warnings?` |
| `log` | `entry`, `merged?` |

## Errors

A result means exit 0. Every other exit is an error whose code is −32000 minus the exit, except the four JSON-RPC standard errors (exit 2): −32700 `rpc/parse`, −32600 `rpc/request`, −32601 `rpc/method`, −32602 `rpc/params`.

| Rule | Exit | Text |
|---|---|---|
| `rpc/parse` | 2 | The message is not JSON. |
| `rpc/request` | 2 | The message is not a JSON-RPC 2.0 request. |
| `rpc/method` | 2 | There is no such method. |
| `rpc/params` | 2 | A parameter is missing, unknown or of the wrong type. |
| `rpc/no-hello` | 2 | The first call on a connection must be rpc.hello. |
| `rpc/version` | 2 | The server does not speak this protocol version. |
| `rpc/key-material` | 2 | A parameter holds key material; give a key's path. |
| `path/outside-root` | 2 | The path leaves the project's root. |
| `file/forbidden` | 2 | This file is not served. |
| `file/too-large` | 2 | The file is larger than 8 MiB. |
| `project/none` | 2 | There is no project here or above. |
| `method/unbound` | 1 | This method is declared but not built yet. |
| `call/cancelled` | 4 | The call was cancelled. |
| `server/running` | 4 | A server already serves this project. |
| `write/locked` | 4 | Another writer holds the project. |
| `base/stale` | 5 | The file changed since the client read it. |
| `rpc/secret` | 5 | The answer would carry a secret; it was withheld. |
| `server/folder` | 5 | The server's folder is not the person's own, or is open to others. |

## Command line

```text
usage: sherpa <command> [operands] [options]
       sherpa serve [--stdio] [--watch <seconds>]
       sherpa --version

Groups (sherpa <group> --help lists their commands):
  approvers
  brief
  delivery
  diagram
  drift
  eval
  file
  finding
  flow
  gate
  gc
  generate
  hand
  hook
  inbox
  ir
  library
  pack
  records
  release
  target
  trace
  vectors
  verdict
  walks
  workspace

Commands:
  init                         Creates a project's records in the current folder.
  check                        Runs every check of the project.
  gc                           Removes the machine files past their limits.
  generate                     Generates the code of the targets.
  drift                        Finds generated files edited by hand.
  replay                       Replays generation from the cache.
  run                          Builds and runs the app on a target.

usage: sherpa approvers <command> …

Commands:
  approvers list               Lists the release approvers.
  approvers simulate           Sets up simulated approvers in a copy.
  approvers trust              Trusts the root of an approvers chain.
  approvers sign               Writes the next version of the approvers chain.

usage: sherpa brief <command> …

Commands:
  brief read                   Reads a brief and its chain of links.
  brief answer                 Answers a brief's open question outside a flow.

usage: sherpa delivery <command> …

Commands:
  delivery show                Reads how an app is delivered.

usage: sherpa diagram <command> …

Commands:
  diagram positions            Reads the positions a person gave to a diagram's nodes.
  diagram layout               Keeps positions of a diagram's nodes.

usage: sherpa drift <command> …

Commands:
  drift restore                Restores generated files edited by hand.

usage: sherpa eval <command> …

Commands:
  eval check                   Checks the evaluation suite.
  eval calibration             Reads the judges' calibration.
  eval run                     Runs the evaluation suite.
  eval canary                  Runs the canary cases.
  eval stability               Measures the stability of the judges.
  eval accept                  Accepts an evaluation run as the new baseline.

usage: sherpa file <command> …

Commands:
  file read                    Reads a file of the project.
  file provenance              Says where a generated file comes from.
  file engine                  Reads what the engine would write for a generated file.

usage: sherpa finding <command> …

Commands:
  finding decide               Decides a finding or a gate's question.

usage: sherpa flow <command> …

Commands:
  flow start                   Starts a flow.
  flow status                  Says where a flow stands and what it waits for.
  flow show                    Reads a flow's record.
  flow cost                    Says what a flow cost its people.
  flow packet-text             Reads the text of a flow's packet.
  flow brief-diff              Shows what a flow changed in its brief.
  flow preview                 Previews a rename before it starts.
  flow next                    Runs one machine step of a flow.
  flow answer                  Answers a question of a flow.
  flow review                  Asks for the review of the brief's open phase.
  flow ready                   Closes a phase of the brief.
  flow propose                 Asks the engine to propose the rest of a phase.
  flow accept                  Accepts proposals of a packet.
  flow amend                   Amends the brief of a flow.
  flow intent                  Gives the intent of a change.
  flow confirm                 Confirms the scenarios of an intent.
  flow accept-scenarios        Accepts proposed scenarios for survivors.
  flow green-light             Gives the one green light of a flow.
  flow decide                  Continues, parks or closes a flow.
  flow resume                  Resumes a parked flow.
  flow rebase                  Moves a flow onto the project's new base.

usage: sherpa gate <command> …

Commands:
  gate results                 Reads the gates' results.
  gate run                     Runs a gate.
  gate approve                 Approves a G5 packet.

usage: sherpa gc <command> …

Commands:
  gc plan                      Lists the machine files past their limits.

usage: sherpa generate <command> …

Commands:
  generate cold                Generates a target's code with no cache.
  generate cold-proof          Proves a cold generation reproduces the tree.
  generate reuse               Writes the cached units of a target again.
  generate plan                Plans a generation.

usage: sherpa hand <command> …

Commands:
  hand list                    Lists the code people keep.

usage: sherpa hook <command> …

Commands:
  hook install                 Installs the commit hook that guards generated code.

usage: sherpa inbox <command> …

Commands:
  inbox list                   Lists the questions waiting for people.
  inbox notify                 Runs the notify command for new and overdue questions.

usage: sherpa ir <command> …

Commands:
  ir read                      Reads an IR file.
  ir refs                      Lists the references to an element.
  ir vectors                   Reads the test vectors of a feature.
  ir views                     Reads the view trees a feature's scenarios reach.
  ir check                     Checks the IR files.
  ir replay                    Replays the IR's operation logs.
  ir outline                   Reads the outline of an IR file.
  ir diagrams                  Lists the diagrams.
  ir diagram                   Reads one diagram.
  ir diagram-text              Exports a diagram as PlantUML or Mermaid.
  ir storyboard                Reads a storyboard.

usage: sherpa library <command> …

Commands:
  library surface              Reads a library's public surface.

usage: sherpa pack <command> …

Commands:
  pack list                    Lists the installed packs.
  pack check                   Checks a pack.
  pack install                 Installs a pack.

usage: sherpa records <command> …

Commands:
  records normalize            Rewrites committed records in canonical layout.

usage: sherpa release <command> …

Commands:
  release show                 Reads the release record.
  release packet-text          Reads the text of a G5 packet.
  release cut                  Cuts a release.

usage: sherpa target <command> …

Commands:
  target show                  Reads the targets.
  target link                  Links a target to an app.
  target unlink                Unlinks a target from an app.
  target secret                Records where a target's secret is kept.
  target check                 Checks a target's settings and tools.

usage: sherpa trace <command> …

Commands:
  trace matrix                 Reads the trace matrix.

usage: sherpa vectors <command> …

Commands:
  vectors write                Writes the test vectors of a feature.

usage: sherpa verdict <command> …

Commands:
  verdict read                 Reads a gate's verdict records on a subject.

usage: sherpa walks <command> …

Commands:
  walks write                  Writes the walks of a feature.

usage: sherpa workspace <command> …

Commands:
  workspace state              Reads the project's whole state at once.

usage: sherpa init [--flow <flow-id>]

Creates a project's records in the current folder.

Method init, a write.
Exits: 0, 2, 5.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa workspace state [--flow <flow-id>]

Reads the project's whole state at once.

Method workspace.state, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa check [--flow <flow-id>]

Runs every check of the project.

Method check, a read: it changes nothing, long (cancellable).
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa gc plan [--flow <flow-id>]

Lists the machine files past their limits.

Method gc.plan, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa gc [--flow <flow-id>]

Removes the machine files past their limits.

Method gc, a write.
Exits: 0, 1, 4.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa records normalize [--paths <string-list>] [--flow <flow-id>]

Rewrites committed records in canonical layout.

Method records.normalize, a write.
Exits: 0, 1, 4.

Parameters:
  --paths                Only these records; every record when omitted. (string-list)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa hook install [--flow <flow-id>]

Installs the commit hook that guards generated code.

Method hook.install, a write.
Exits: 0, 1, 4.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa brief read <brief> [--flow <flow-id>]

Reads a brief and its chain of links.

Method brief.read, a read: it changes nothing.
Exits: 0, 2.

Parameters:
  <brief>                The brief's name. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa brief answer <brief> <question> --answer <string> [--key <key-path>] [--flow <flow-id>]

Answers a brief's open question outside a flow.

Method brief.answer, a write, records a person's act.
Exits: 0, 2, 4, 5.

Parameters:
  <brief>                The brief's name. (string)
  <question>             The open question, `Q-n`. (string)
  --answer               The person's words. (string)
  --key                  The path of the signing key, when the project signs. (key-path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow start [--kind <create|spec|code>] [--brief <string>] [--request <string>] [--ir <string>] [--intent <string>] [--element <string>] [--to <string>] [--derived <string-list>] [--asset <path>] [--target <string>] [--diff <string>] [--path <path>] [--branch] [--worktree <path>] [--key <key-path>]

Starts a flow.

Method flow.start, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  --kind                 The kind of flow. (create|spec|code)
  --brief                The brief (create, feature). (string)
  --request              The person's request (create, feature). (string)
  --ir                   The frozen IR file (intent, refactor). (string)
  --intent               The person's intent (intent). (string)
  --element              The element to rename (refactor). (string)
  --to                   The element's new name (refactor). (string)
  --derived              The derived names the person ticked (refactor). (string-list)
  --asset                The asset a person changed (asset). (path)
  --target               The target (diff, unit). (string)
  --diff                 The unified diff of generated code (diff). (string)
  --path                 The person unit's path (unit). (path)
  --branch               Starts a branch `flow/<id>` in git. (boolean)
  --worktree             A code flow lives in a git worktree at this folder, on `flow/<id>` from `HEAD`. (path)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow status <id>

Says where a flow stands and what it waits for.

Method flow.status, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The flow. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow show <id>

Reads a flow's record.

Method flow.show, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The flow. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow cost <id>

Says what a flow cost its people.

Method flow.cost, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The flow. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow packet-text <id> --packet <hash>

Reads the text of a flow's packet.

Method flow.packetText, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The flow. (flow-id)
  --packet               The hash of the packet the person saw. (hash)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow brief-diff <id>

Shows what a flow changed in its brief.

Method flow.briefDiff, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The flow. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow preview --ir <string> --element <string> --to <string>

Previews a rename before it starts.

Method flow.preview, a read: it changes nothing.
Exits: 0, 2, 5.

Parameters:
  --ir                   The frozen IR file. (string)
  --element              The element to rename. (string)
  --to                   Its new name. (string)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow next <id>

Runs one machine step of a flow.

Method flow.next, a write, long (cancellable).
Exits: 0, 1, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow answer <id> [--question <string>] --text <string> [--key <key-path>]

Answers a question of a flow.

Method flow.answer, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --question             The question; the first waiting when omitted. (string)
  --text                 The answer: an option, or the person's words. (string)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow review <id> [--key <key-path>]

Asks for the review of the brief's open phase.

Method flow.review, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow ready <id> --phase <functional|architecture> --packet <hash> [--then <interview|propose|unchanged>] [--key <key-path>]

Closes a phase of the brief.

Method flow.ready, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --phase                The phase the person closes. (functional|architecture)
  --packet               The hash of the packet the person saw. (hash)
  --then                 What follows a functional link. (interview|propose|unchanged)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow propose <id> [--key <key-path>]

Asks the engine to propose the rest of a phase.

Method flow.propose, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow accept <id> --packet <hash> [--all] [--named <string-list>] [--change <json>] [--key <key-path>]

Accepts proposals of a packet.

Method flow.accept, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --packet               The hash of the packet the person saw. (hash)
  --all                  Accepts every proposal not named otherwise. (boolean)
  --named                The proposals accepted by name. (string-list)
  --change               Proposals changed: `[{proposal, text}]`. (json)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow amend <id> --text <string> [--about <string-list>] [--packet <hash>] [--key <key-path>]

Amends the brief of a flow.

Method flow.amend, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --text                 The amendment, in the person's words. (string)
  --about                The brief entries it is about. (string-list)
  --packet               The packet the person saw. (hash)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow intent <id> --text <string> [--neutral] [--key <key-path>]

Gives the intent of a change.

Method flow.intent, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --text                 The intent, in the person's words. (string)
  --neutral              The change keeps behaviour as it is. (boolean)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow confirm <id> --packet <hash> [--key <key-path>]

Confirms the scenarios of an intent.

Method flow.confirm, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --packet               The hash of the packet the person saw. (hash)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow accept-scenarios <id> --ir <string> --packet <hash> [--accept <string-list>] [--equivalent <json>] [--change <string>] [--key <key-path>]

Accepts proposed scenarios for survivors.

Method flow.acceptScenarios, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --ir                   The IR file the proposals are for. (string)
  --packet               The hash of the packet the person saw. (hash)
  --accept               The proposals accepted; `all` for every one. (string-list)
  --equivalent           Survivors declared equivalent: `[{mutant, reason}]`. (json)
  --change               A change asked for, in the person's words. (string)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow green-light <id> --packet <hash> [--key <key-path>]

Gives the one green light of a flow.

Method flow.greenLight, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --packet               The hash of the packet the person saw. (hash)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow decide <id> --choice <continue|park|close> [--packet <hash>] [--key <key-path>]

Continues, parks or closes a flow.

Method flow.decide, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --choice               What becomes of the flow. (continue|park|close)
  --packet               The packet the person saw. (hash)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow resume <id> [--key <key-path>]

Resumes a parked flow.

Method flow.resume, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa flow rebase <id> [--key <key-path>]

Moves a flow onto the project's new base.

Method flow.rebase, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  <id>                   The flow. (flow-id)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa inbox list [--flow <flow-id>]

Lists the questions waiting for people.

Method inbox.list, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa inbox notify [--flow <flow-id>]

Runs the notify command for new and overdue questions.

Method inbox.notify, a write.
Exits: 0, 1, 4.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa gate results [--gate <G1|G2|G3|G4|G5>] [--subject <string>] [--flow <flow-id>]

Reads the gates' results.

Method gate.results, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --gate                 One gate; every gate when omitted. (G1|G2|G3|G4|G5)
  --subject              One subject; every subject when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa verdict read --gate <G1|G2|G3|G4|G5> --subject <string> [--flow <flow-id>]

Reads a gate's verdict records on a subject.

Method verdict.read, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --gate                 The gate. (G1|G2|G3|G4|G5)
  --subject              The subject. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa gate run --gate <G1|G2|G3|G4|G5> [--subject <string>] [--target <string>] [--online] [--flow <flow-id>]

Runs a gate.

Method gate.run, a write, long (cancellable).
Exits: 0, 1, 2, 3, 4, 5.

Parameters:
  --gate                 The gate. (G1|G2|G3|G4|G5)
  --subject              One subject; every subject when omitted. (string)
  --target               One target; every target when omitted. (string)
  --online               G5: run the `online` layer too. (boolean)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa gate approve <gate> <subject> --packet <hash> [--key <key-path>] [--flow <flow-id>]

Approves a G5 packet.

Method gate.approve, a write, records a person's act.
Exits: 0, 2, 4, 5.

Parameters:
  <gate>                 The gate (G5 only). (G1|G2|G3|G4|G5)
  <subject>              The artifact, `<composition>@<target>[:<env>]`. (string)
  --packet               The hash of the packet the person saw. (hash)
  --key                  The path of the signing key, when the project signs. (key-path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa finding decide <finding> --flow <flow-id> --chose <string> [--reason <string>] [--key <key-path>]

Decides a finding or a gate's question.

Method finding.decide, a write, records a person's act.
Exits: 0, 2, 3, 4, 5.

Parameters:
  --flow                 The flow the finding belongs to. (flow-id)
  <finding>              The finding or question. (string)
  --chose                The option chosen. (string)
  --reason               Why, in the person's words. (string)
  --key                  The path of the signing key, when the project signs. (key-path)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir read <id> [--version <string>] [--view <yaml|markdown>] [--flow <flow-id>]

Reads an IR file.

Method ir.read, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The IR file's ID. (string)
  --version              A frozen version, read from its copy. (string)
  --view                 The YAML text (default) or the Markdown view. (yaml|markdown)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir refs <ir> <element> [--flow <flow-id>]

Lists the references to an element.

Method ir.refs, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <ir>                   The IR file. (string)
  <element>              The element. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir vectors <id> [--version <string>] [--flow <flow-id>]

Reads the test vectors of a feature.

Method ir.vectors, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The IR file's ID. (string)
  --version              A frozen version, read from its copy. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir views <id> [--version <string>] [--flow <flow-id>]

Reads the view trees a feature's scenarios reach.

Method ir.views, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The IR file's ID. (string)
  --version              A frozen version, read from its copy. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa trace matrix [--brief <string>] [--flow <flow-id>]

Reads the trace matrix.

Method trace.matrix, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --brief                One brief; every brief when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir check [--id <string>] [--flow <flow-id>]

Checks the IR files.

Method ir.check, a read: it changes nothing, long (cancellable).
Exits: 0, 1.

Parameters:
  --id                   One IR file; every file when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir replay [--flow <flow-id>]

Replays the IR's operation logs.

Method ir.replay, a read: it changes nothing, long (cancellable).
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir outline <id> [--version <string>] [--flow <flow-id>]

Reads the outline of an IR file.

Method ir.outline, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The IR file's ID. (string)
  --version              A frozen version, read from its copy. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir diagrams [--id <string>] [--version <string>] [--flow <flow-id>]

Lists the diagrams.

Method ir.diagrams, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --id                   One IR file or brief; every subject when omitted. (string)
  --version              A frozen version, read from its copy. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir diagram <diagram> [--version <string>] [--known <hash>] [--flow <flow-id>]

Reads one diagram.

Method ir.diagram, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <diagram>              The diagram's ID. (string)
  --version              A frozen version, read from its copy. (string)
  --known                The hash the client holds; answered `unchanged` when equal. (hash)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir diagram-text <diagram> --format <plantuml|mermaid> [--version <string>] [--flow <flow-id>]

Exports a diagram as PlantUML or Mermaid.

Method ir.diagramText, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <diagram>              The diagram's ID. (string)
  --format               The text format. (plantuml|mermaid)
  --version              A frozen version, read from its copy. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa ir storyboard <id> [--version <string>] [--flow <flow-id>]

Reads a storyboard.

Method ir.storyboard, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <id>                   The IR file's ID. (string)
  --version              A frozen version, read from its copy. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa diagram positions <diagram> [--flow <flow-id>]

Reads the positions a person gave to a diagram's nodes.

Method diagram.positions, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <diagram>              The diagram's ID. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa diagram layout <diagram> --positions <json> [--base <hash>] [--flow <flow-id>]

Keeps positions of a diagram's nodes.

Method diagram.layout, a write.
Exits: 0, 2, 4, 5.

Parameters:
  <diagram>              The diagram's ID. (string)
  --positions            The positions: `{<node ID>: {x, y}}`; null removes one. (json)
  --base                 The version of the file as the client read it. (hash)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa vectors write <id> [--flow <flow-id>]

Writes the test vectors of a feature.

Method vectors.write, a write.
Exits: 0, 1, 2, 4.

Parameters:
  <id>                   The IR file's ID. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa walks write <id> [--flow <flow-id>]

Writes the walks of a feature.

Method walks.write, a write.
Exits: 0, 1, 2, 4.

Parameters:
  <id>                   The IR file's ID. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa generate [--target <string>] [--flow <flow-id>]

Generates the code of the targets.

Method generate, a write, long (cancellable).
Exits: 0, 1, 2, 4, 5.

Parameters:
  --target               One target; every target when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa generate cold <target> [--flow <flow-id>]

Generates a target's code with no cache.

Method generate.cold, a write, long (cancellable).
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa generate cold-proof <target> [--k <count>] [--n <count>] [--units <string-list>] [--flow <flow-id>]

Proves a cold generation reproduces the tree.

Method generate.coldProof, a write, long (cancellable).
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --k                    The runs; 3 when omitted. (count)
  --n                    The units chosen; 3 when omitted. (count)
  --units                The units to prove, instead of a choice. (string-list)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa generate reuse <target> --from <string> [--flow <flow-id>]

Writes the cached units of a target again.

Method generate.reuse, a write.
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --from                 The folder of the other project whose generated tree is read. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa drift restore [--target <string>] [--path <path>] [--flow <flow-id>]

Restores generated files edited by hand.

Method drift.restore, a write.
Exits: 0, 1, 2, 4, 5.

Parameters:
  --target               One target; every target when omitted. (string)
  --path                 One file; every drifted file when omitted. (path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa generate plan [--target <string>] [--flow <flow-id>]

Plans a generation.

Method generate.plan, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --target               One target; every target when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa drift [--target <string>] [--flow <flow-id>]

Finds generated files edited by hand.

Method drift, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --target               One target; every target when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa hand list [--target <string>] [--flow <flow-id>]

Lists the code people keep.

Method hand.list, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --target               One target; every target when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa file read <path> [--flow <flow-id>]

Reads a file of the project.

Method file.read, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <path>                 A path relative to the project's root. (path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa file provenance <path> [--flow <flow-id>]

Says where a generated file comes from.

Method file.provenance, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <path>                 A path relative to the project's root. (path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa file engine <path> [--flow <flow-id>]

Reads what the engine would write for a generated file.

Method file.engine, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <path>                 A path relative to the project's root. (path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa replay [--target <string>] [--flow <flow-id>]

Replays generation from the cache.

Method replay, a read: it changes nothing, long (cancellable).
Exits: 0, 1, 2.

Parameters:
  --target               One target; every target when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa pack list [--flow <flow-id>]

Lists the installed packs.

Method pack.list, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa pack check <pack> [--flow <flow-id>]

Checks a pack.

Method pack.check, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <pack>                 The pack's target or folder. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa library surface <app> <target> [--flow <flow-id>]

Reads a library's public surface.

Method library.surface, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  <app>                  The composition. (string)
  <target>               The target. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa pack install <target> [--force] [--flow <flow-id>]

Installs a pack.

Method pack.install, a write.
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --force                Replaces an installed copy whole. (boolean)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa target show [--target <string>] [--app <string>] [--env <debug|release>] [--flow <flow-id>]

Reads the targets.

Method target.show, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --target               One target; every target when omitted. (string)
  --app                  The app; the project's only app when omitted. (string)
  --env                  The environment; `release` when omitted. (debug|release)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa release show [--app <string>] [--flow <flow-id>]

Reads the release record.

Method release.show, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --app                  The app; the project's only app when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa release packet-text [--app <string>] --packet <hash> [--flow <flow-id>]

Reads the text of a G5 packet.

Method release.packetText, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --app                  The app; the project's only app when omitted. (string)
  --packet               The hash of the packet the person saw. (hash)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa delivery show [--app <string>] [--flow <flow-id>]

Reads how an app is delivered.

Method delivery.show, a read: it changes nothing.
Exits: 0, 1, 2.

Parameters:
  --app                  The app; the project's only app when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa approvers list [--flow <flow-id>]

Lists the release approvers.

Method approvers.list, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa target link <target> --set <json> [--app <string>] [--machine] [--key <key-path>] [--base <hash>] [--flow <flow-id>]

Links a target to an app.

Method target.link, a write, records a person's act.
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --set                  The values: `[{field, env?, value}]`; never a secret's value. (json)
  --app                  The app; the project's only app when omitted. (string)
  --machine              Machine values go to `machine.yaml`, for every project. (boolean)
  --key                  The path of the signing key, when the project signs. (key-path)
  --base                 The version of the file as the client read it. (hash)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa target unlink <target> --fields <string-list> [--app <string>] [--key <key-path>] [--base <hash>] [--flow <flow-id>]

Unlinks a target from an app.

Method target.unlink, a write, records a person's act.
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --fields               The fields removed (`field` or `field@env`). (string-list)
  --app                  The app; the project's only app when omitted. (string)
  --key                  The path of the signing key, when the project signs. (key-path)
  --base                 The version of the file as the client read it. (hash)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa target secret <target> <field> [--ref <string>] [--prompt] [--flow <flow-id>]

Records where a target's secret is kept.

Method target.secret, a write.
Exits: 0, 1, 2, 3, 4, 5.

Parameters:
  <target>               The target. (string)
  <field>                The secret's field. (string)
  --ref                  Where the secret's value is kept, never the value. (string)
  --prompt               Reads the value from the terminal without echo into the credential store (command line only). (boolean)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa approvers simulate [--flow <flow-id>]

Sets up simulated approvers in a copy.

Method approvers.simulate, a write.
Exits: 0, 1, 4, 5.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa approvers trust <root> [--flow <flow-id>]

Trusts the root of an approvers chain.

Method approvers.trust, a write.
Exits: 0, 1, 2, 4, 5.

Parameters:
  <root>                 The SHA-256 of the chain's first version, as shown to the person. (hash)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa target check [--target <string>] [--app <string>] [--env <debug|release>] [--online] [--flow <flow-id>]

Checks a target's settings and tools.

Method target.check, a write, long (cancellable).
Exits: 0, 1, 2, 4, 5.

Parameters:
  --target               One target; every target when omitted. (string)
  --app                  The app; the project's only app when omitted. (string)
  --env                  The environment; `release` when omitted. (debug|release)
  --online               Run the `online` checks too. (boolean)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa run <target> [--app <string>] [--flow <flow-id>]

Builds and runs the app on a target.

Method run, a write, long (cancellable).
Exits: 0, 1, 2, 4, 5.

Parameters:
  <target>               The target. (string)
  --app                  The app; the project's only app when omitted. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa release cut <app> [<version>] [--key <key-path>] [--flow <flow-id>]

Cuts a release.

Method release.cut, a write, records a person's act.
Exits: 0, 1, 2, 3, 4, 5.

Parameters:
  <app>                  The composition. (string)
  <version>              The release's version; without it the head is shown and nothing is cut. (string)
  --key                  The path of the signing key, when the project signs. (key-path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa approvers sign [--add <json>] [--remove <string-list>] [--key <key-path>] [--flow <flow-id>]

Writes the next version of the approvers chain.

Method approvers.sign, a write, records a person's act.
Exits: 0, 1, 2, 4, 5.

Parameters:
  --add                  People added: `[{id, name, key}]`, `key` the path of a public key file. (json)
  --remove               The IDs of the people removed. (string-list)
  --key                  The path of the signing key, when the project signs. (key-path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa eval check [--flow <flow-id>]

Checks the evaluation suite.

Method eval.check, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa eval calibration [--flow <flow-id>]

Reads the judges' calibration.

Method eval.calibration, a read: it changes nothing.
Exits: 0, 1.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa eval run [--case <string-list>] [--role <string>] [--flow <flow-id>]

Runs the evaluation suite.

Method eval.run, a write, long (cancellable).
Exits: 0, 1, 2, 4, 5.

Parameters:
  --case                 Only these cases; every case when omitted. (string-list)
  --role                 Only this role's cases. (string)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa eval canary [--flow <flow-id>]

Runs the canary cases.

Method eval.canary, a write, long (cancellable).
Exits: 0, 1, 4, 5.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa eval stability [--flow <flow-id>]

Measures the stability of the judges.

Method eval.stability, a write, long (cancellable).
Exits: 0, 1, 4, 5.

Parameters:
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.

usage: sherpa eval accept <run> [--key <key-path>] [--flow <flow-id>]

Accepts an evaluation run as the new baseline.

Method eval.accept, a write, records a person's act.
Exits: 0, 2, 4, 5.

Parameters:
  <run>                  The run accepted. (string)
  --key                  The path of the signing key, when the project signs. (key-path)
  --flow                 Runs the call on the worktree where this flow lives. (flow-id)

Global options: --root <folder>, --json, --now <time>, --flow <id>, --allow-env, --help.
```
