# Building an IDE on Sherpa

> **Before the rewrite.** This document describes the TypeScript engine as it was at tag `legacy-final`. It is an input to `docs/rewrite/spec/` and is rewritten at milestone M11 of `docs/rewrite/plan.md`.

The document to build an IDE from. It says what the person sees, which calls the IDE makes and in what order, where a person acts, what each event means on screen, and which screens to build. The wire format, every method's parameters and every error are in [the protocol](protocol.md); this guide names them and does not repeat them. Decisions 0170 (the two flows), 0171 (the facade), 0172 (the incremental interview) and 0183 (one green light per flow).

## 1. The model: two flows, one record underneath

A person sees two linear flows. Nothing else is a process they start.

- **Flow A, specification to code.** The first time, and for every later change of the specification. It enters by one of:
  - an **interview** for a new app (`mode: "create"`, a brief and what the developer asks for);
  - an **incremental interview** for a new feature of an existing app (`mode: "spec"`, the app's brief and the request, 0172);
  - a **typed intent** on a frozen feature (`mode: "spec"`, the feature and the intent);
  - a **refactor** (`mode: "spec"`, `ir`, `refactor: {kind: "rename", element, to, derived?}`): the engine makes it with no model call; `flow.preview` shows it first, with the derived names to tick. A person never edits the IR (S1-18); `mode: "create"` with `irs` takes the first drafts the IR writer made.

  Then G1 when the brief changed (the person confirms the brief: an answer), G2 (Verify, and every guess of G2's probe goes to a person), the flow's one **green light**, and G4. The green light is the only approval of a flow (0183): after it only programs run, which freeze the IR, write the native code of iOS and Android and run G3, whose verdicts are recorded by the engine. A failure after it sends the flow back to iteration.
- **Flow B, code to specification to code.** A person edited one target's code (`mode: "code"`, the target and the diff). The engine tries the token rung (the edit is a design token's value), else backports the edit into the IR (M8: the diff reader asks, the person says the intent, the scenario writer proposes, the person confirms the scenarios, the reviser revises, the checks run on the code). Then the same G2, green light and G4: both targets are written again from the updated IR.

Underneath both is the **session record**, `.sherpa/changes/CH-n.yaml`: its ID (`CH-n`) is the flow's ID. It holds the base the flow started from, its decisions, its costs and its numbers. The IDE shows the flow, and reads the record only to show details.

## 2. The phase spine

One spine for both flows; flow B adds two phases before `ir`. `freeze`, `generate` and `g3` run inside the green light: a flow at rest is at `green-light` while its packet is staged and waits for the person, then at `g4`. During the green light, the `progress` events name these parts.

```mermaid
flowchart LR
  subgraph A["flow A"]
    interview --> brief --> g1
  end
  subgraph B["flow B"]
    diff --> backport
  end
  g1 --> ir
  backport --> ir
  ir --> g2 --> gl["green-light"]
  subgraph R["after the green light: programs only"]
    freeze --> generate --> g3
  end
  gl --> freeze
  g3 --> g4 --> done
```

| Phase | What happens | Who acts |
| --- | --- | --- |
| `interview` | The interviewer asks; the developer answers (or types the intent, for an intent on a frozen feature) | person |
| `brief` | The brief is written from the transcript; a brief its checks refuse waits here | machine, then person |
| `g1` | G1's packet on the brief; a person confirms it (an answer, kept with the flow) | person |
| `diff` | B: the diff reader reads the edit and asks | machine, then person |
| `backport` | B: intent, scenarios (confirmed by a person), the reviser, the checks on the code, divergences | both |
| `ir` | The IR writer (A), the scenario writer, the scenarios confirmed, the reviser | both |
| `g2` | Verify on the drafts (blocking checks by programs, the judges' advice), questions about the drafts | machine, then person |
| `green-light` | The green light's packet, staged in a copy (freeze, code, G3, G4 run there first); the person gives the one green light | machine, then person |
| `freeze`, `generate`, `g3` | After the green light: the drafts frozen in order, both targets written again, G3's verdicts recorded | nobody: programs only |
| `g4` | G4 on every app that holds the flow's IR | machine |
| `done` | The flow is over | — |

A token edit of flow B goes from `diff` straight to `green-light`. A refactor runs its `refactor` step (phase `ir`), then goes to `g2`.

## 3. The call sequence

### Connect

1. Start `sherpa serve --root <project>` (standard input and output) or `sherpa serve --port <n> --token-file <f>` (WebSocket on 127.0.0.1). The package is private and not published: `sherpa` is `dist/cli/main.js` of the engine's repository after `npm run build` (`node <repo>/dist/cli/main.js serve …`), or the sources through `npx tsx <repo>/src/cli/main.ts serve …`. A bare `sherpa` on the `PATH` exists only after `npm link` or a global install from the repository.
2. `rpc.hello {protocol: "1.1", client: {name, version}}`. The answer gives the methods, the events, the capabilities (`signing`: whether the project signs its acts, `"none"` or `"ssh"`; `acts`: whether this connection may give them, `"local"` or `"none"`) and the root.
3. `workspace.state` for the tree; then keep it current from the events (§5).

### Flow A, a new app

```
flow.start {mode: "create", brief: "notes", request: "<what the developer asks for>"}   → the record, CH-1
loop:
  flow.status {id: "CH-1"}
    waiting == null      → flow.next {id}                        (the interviewer, G1's packet, the IR writer,
                                                                    the scenario writer, Verify, the green light's packet, G4)
    waiting.act == "flow.answer"  → flow.answer {id, answer, question: "T-n"}
    waiting.act == "flow.confirm" → show the packet (the brief, or the scenarios), then flow.confirm {id, packet: waiting.packet, key?}
    waiting.act == "flow.greenLight" → show the packet, then flow.greenLight {id, packet: waiting.packet, key?}
    waiting.act == "question.close" → question.close {brief: waiting.subject, question: q.id, answer?, convention?, key?}  for each q of waiting.questions
    waiting.act == "finding.decide" → for each q of waiting.questions, what a judge of G2 asks before the green light (S2-02):
                                      keep the IR → finding.decide {gate: q.gate, artifact: q.artifact, id: q.id, action: "dismiss", reason: "answered by …", key?}
                                      change it   → finding.decide {gate: q.gate, artifact: q.artifact, id: q.id, action: "uphold", reason: <what to change>, key?}
                                      (q.default is the answer the engine proposes; a change sends the flow to the reviser, then Verify)
    waiting.act == "flow.answer", q.by == "failure" → what failed after the green light, or while its packet was staged (S2-05, 0187):
                                      nothing changed in the project; flow.answer {id, question: q.id, answer: "<spec|hand|pack>: why"}
                                      on code people own (q.hand = {target, path}): "<keep|accept|adapt>: why"
                                      (spec, keep → the reviser, then Verify; hand, pack, accept, adapt → waiting "unblock" until flow.next)
    waiting.act == "flow.answer", q.by == "evaluator" → what the evaluator could not confirm (S2-06, 0188); waiting.why says the green light
                                      is not proposed yet: flow.answer {id, question: q.id, answer: "yes: why" | "no: what changes"}
                                      (all yes → the packet is staged again and waits for the green light; a no → the reviser, then Verify)
    waiting.act == "flow.answer", q.by == "crossplatform" → an edit kept on one platform adds something a user notices (S2-07, 0189):
                                      flow.answer {id, question: q.id, answer: "accept: why" | "refuse: why"}  (a proposal)
                                      or "keep: why" | "set aside: why"  (a vocabulary gap: the extension is recorded as a follow-up)
    phase == "done"      → stop
```

The phases seen: `interview`, `g1`, `ir`, `g2`, `green-light`, `g4`, `done`. One decision, the green light; the brief confirmed at G1 is an answer.

### Flow A, an existing app

- A typed intent: `flow.start {mode: "spec", ir: "notes.feature", intent: "<the person's words>", key?}`. The intent is recorded and signed at once; the loop goes `ir` (scenarios, then **confirm scenarios**), `g2`, `green-light`, `g4`, `done`.
- A refactor: `flow.preview {ir, refactor}` shows what it changes and the derived names; the person ticks some and proposes it, `flow.start {mode: "spec", ir, refactor}`. The engine's `refactor` step renames in a copy and brings the drafts in at once; the loop then goes `g2`, `green-light`, `g4`, `done`: one green light. A locked scenario the rename touches stays locked: it differs from what the person confirmed only by the rename.
- A new feature: `flow.start {mode: "spec", brief: "notes", request: "<the new request>"}`. The loop goes `interview` (an incremental interview: only what the brief does not settle), `g1` (the brief with the new statements), `ir` (the writer proposes the new files beside the frozen ones), `g2`, `green-light`, `g4`, `done`. The interview is a transcript of its own, `<brief>.<n>` (in `flow.status`'s `change.transcript`), whose turns go on numbering from the brief's last; at `g1` the IDE shows the brief with the added and changed entries marked (each names its transcript in `interview`). After `ir`, `change.irs` lists the new files and the new versions of frozen ones the writer edited, in the order the green light freezes them.

### Flow B

```
write the person's edit to the files under generated/<target>/   (the engine reads the bytes on disk)
flow.start {mode: "code", target: "ios", diff: "<unified diff of the edit, paths relative to the target's root>"}
loop on flow.status as above; the acts B adds:
  waiting.act == "flow.answer"  with questions by "reader"     → flow.answer {id, question: "Q1", answer}
  waiting.act == "flow.intent"                                  → flow.intent {id, text, key?}
  waiting.act == "flow.resolve" with questions by "divergence" → flow.resolve {id, question, answer: code|intent|platform}
  waiting.act == "flow.decide"  (an exception packet)          → flow.decide {id, choice: freeze|close|park, key?}
```

The diff and the disk: without `worktree` the engine does **not** apply the diff. It keeps it (`.sherpa/changes/CH-n/diff.patch`) to know which files and which IR the edit touches and to show the diff reader, and the checks read the bytes that are on disk. So the edit must already be in the files when the flow starts, and stay there until the green light. Paths in the diff are relative to the target's root (the pack's `root`, by default `generated/<target>`), with or without `a/` and `b/`. With `worktree`, the engine makes the worktree from `HEAD` and applies the diff there with `git apply --directory=<target root>`: the edit is then based on the committed code, not on uncommitted changes. The engine does not serve the bytes it wrote for an edited file (the lock holds their hash only): an IDE that shows the edit as a diff keeps its own copy of the bytes before the edit.

A neutral edit (the code changes nothing the specification sees) reaches `green-light` with its packet still to stage. The fate is chosen on the `flow.next` that stages it (when `flow.status` gives `green-light-packet` as the next step): `flow.next {id, fate: "platform-only", reason: "neutral"|"platform-quirk"}` keeps the edit on this platform only; with no fate the packet is staged with the engine's (set aside). Once the packet is staged (`waiting.act: "flow.greenLight"`), `flow.next` with the same fate runs nothing; another fate stages another packet, and the one shown before is refused by its hash.

### The acts that sign

`flow.confirm`, `flow.greenLight`, `flow.intent`, `flow.decide`, `question.close`, `finding.decide` and `gate.approve` (G5 only: G1, G2 and G3 take no approval of their own, 0183) are a person's acts. In a project that does not sign (`signing: none`, the default) they record the git author of the server's machine and take no key. In one that signs (`signing: ssh`) they sign with the person's key **on the server's machine**: the IDE never sends a key; it names a key file by its path in `key`, or sends nothing and the server takes the key of the person's settings (none there is refused: exit 5, `signing/no-key`). There are no roles: any person may give any act (0178). A connection that is not over loopback cannot give an act (`-32004`, `capabilities.acts: "none"`). What a person confirms or gives a green light to is always a packet they were shown: `flow.confirm` and `flow.greenLight` take the hash `flow.status` gave in `waiting.packet`, and any other hash is refused.

## 4. Where a person acts: `waiting`

`flow.status` gives `waiting: null` when the next step is the machine's, and otherwise:

```ts
interface Waiting {
  who: "person" | "machine";      // any person of the project (no roles, 0178)
  what: "answer" | "intent" | "confirm" | "green-light" | "resolve" | "decide" | "resume" | "rebase" | "unblock";
  act: string;                    // the method that does it: flow.answer, flow.intent, flow.confirm, flow.greenLight,
                                  // flow.resolve, flow.decide, flow.resume, flow.rebase, question.close, finding.decide (a judge's
                                  // question, S2-02); flow.show or flow.next for "unblock"
  subject?: string;               // the brief, the IR or the flow it is about
  confirm?: "brief" | "scenarios"; // for confirm: what the person confirms (an answer, 0183)
  packet?: string;                // for confirm and green-light: the hash of the packet shown
  questions?: FlowQuestion[];
  why?: string;                   // in words, when nothing else says it
}
interface FlowQuestion { id: string; by: string; question: string; options?: string[]; default?: string; about?: string[];
                         gate?: string; artifact?: string;    // a judge's question (by "g2.finding", "g2.guess" or "g2.escalated"):
                                                              // where finding.decide finds it; about[0] is the file it names (S2-02)
                         judged?: { judge: string; check: string; element: string; evidence: object; advisoryWhy?: string } }
```

`questions` is the one place every question a person answers arrives: the interviewer's (`by: "interviewer"`, `T-n`), the diff reader's (`reader`, `Q1`, `Q2`, …, no hyphen), a divergence's (`divergence`, numbered the same way), the brief's open questions at G1 (`brief`), the reviser's questions about a draft (`reviser`), and **G2's probe guesses** (`g2.guess`): whatever the probe says an implementer would have to guess goes to a person (decisions 0160, 0161), and `questions` holds the open ones (`by` names the judge). The other judges' findings follow the ordinary rule (the author answers; a person decides after two rounds). The brief's open questions are the ones numbered `Q-n`. Show options as buttons with the default marked; a free answer is always allowed.

`what: "unblock"` means the flow cannot go on by itself and nobody has a packet to act on: show `why` (Verify blocks after the reviser's attempts, the writer could not write files the checks accept, G1 fails); `flow.next` tries the step again once the person fixed the cause.

To show a packet before the act: the brief's with `gate.packet {gate: "G1", artifact}`; the scenarios' with `flow.packet {id}` (a read); the green light's with the text `flow.next` returned when it staged it (`result.text`), with `flow.packetText {id, packet}` (kept by hash), or with `flow.greenLightPacket {id, fate?, reason?}` (a long write: it stages it again in a copy, from the caches). The hash shown must be `waiting.packet`.

The record does not keep a packet's text: `change.asked.packet` is its hash. An IDE that lost the text (a restart, a second window) asks for it again: `flow.packetText` with `waiting.packet`, `flow.greenLightPacket` with the `fate` and `reason` of `change.asked`, or `gate.packet` for the brief. If the hash it gets differs from `waiting.packet`, it does not offer the act and reads `flow.status` again.

## 5. Events, and what the IDE shows for each

| Event | When | What the IDE does |
| --- | --- | --- |
| `stage` | a call that writes started, finished, failed or was cancelled | a spinner on the flow panel and the subject; on `finished`/`failed`, read `flow.status` again |
| `progress` | a long call made a model call or started a part of a flow's step (`change`, `step`, `done`, `of`, `what`) | the phase bar's current segment with "`what` (`done`/`of`)", and the running cost (`costUsd`) |
| `finding` | a gate found something, or a finding was answered | a badge on the IR in the tree, a line in the findings view |
| `approval` | a person gave a green light, or approved a release (G5) | a check on the flow and on the IRs it names in the tree |
| `waiting` | a call ended because a person must act (exit 3) | an item in the inbox; read `flow.status` for the questions |
| `workspace` | files changed, by a call or outside the server | refresh the changed nodes of the tree and any open editor (`ir.read`, `file.read`) |
| `inbox` | an inbox entry was born, fell due, was delegated, parked or went away | the inbox |
| `release` | a target or release setting changed, or a store floor or signing material falls due | the targets and release screen |
| `log` | an entry of the run log | an optional log console |

There is no `flow` event: after any `stage` that finished, a `waiting` or a `workspace`, the IDE reads `flow.status` of the flows it shows.

## 6. Cancel, behind and rebase, costs and numbers

- **Cancel.** Every `flow.next`, `flow.greenLight` and advanced step that calls a model or runs a tool is long: `rpc.cancel {id}` stops it (exit 4) at its next model call or tool run; Verify, the green light's packet, the green light and `ready` also stop between their parts. The flow stays at its last step done, and `flow.next` runs the step again. A model call in progress does not finish first: the engine stops waiting for it. A green light is applied in a copy and swapped in whole (0180): one that stops part way changed nothing in the project, and the flow can ask for it again.
- **Behind.** A flow is `behind` when a frozen IR it did not freeze itself moved, or its base branch moved. `flow.status` then gives `step: "rebase"` and `waiting.act: "flow.rebase"`, with `behind` saying why. Its scenarios confirmed and its green light no longer count and a staged packet (`asked`) is void; the brief's confirmation stands. `flow.rebase {id}` takes the new base and sends the flow back to the first decision it lost.
- **Costs and numbers.** `flow.cost {id}`: dollars, machine minutes, and people (decisions, interactions, human minutes). `flow.count {id}`: each decision and interaction. `flow.status.count` has the counts. Show them on the flow panel. A cap of `budgets.change` stops a step with exit 3 and a `waiting` event: before the diff reader, the scenario writer and the reviser it reads `soft` and `hard` only; before Verify, the green light's packet and the green light it reads `softHighRisk` and `hardHighRisk` for a high-risk IR. The other steps check no cap of the flow; a run, IR or gate budget (`budgets.run|ir|gate`) pauses a call with exit 4.

## 7. Two clients, and a worktree

- Two clients on one server are served in order: writes run one at a time; reads at once. A write names the version of the artifact it read (`base`, from `ir.read`, `file.read`, `workspace.state`); a stale one is refused with `-32001` and the live version: reload and show the person what changed.
- A flow started with `worktree` lives in that git worktree. Its later steps go to **a second server** started on that folder (`sherpa serve --root <worktree>`): the IDE opens a second connection and shows the flow from it. The parameter `change`, which would let one server serve both, is reserved.

## 8. What the IDE never does

- It writes no file of the project itself: not an IR, not a brief, not a record, not generated code. Every change goes through the engine: the flow's methods (a person's IR change is a spec flow, S1-18), and `ir.bump`. An IR draft is valid only as the end of its recorded chain (0047); a file written beside the engine is `ir/hand-edited`.
- It never holds or sends key material, and never signs over a connection that is not local.
- It never orders the machine steps itself: `flow.next` runs the one the engine says. The advanced `flow.<step>` methods are for scripts, except `flow.packet`, `flow.packetText` and `flow.greenLightPacket`, which an IDE uses only to show a packet (§4).
- It never takes a default for a person: a question waits until a person answers or a due date passes (`inbox`).

## 9. Suggested screens

- **Project tree** (`workspace.state`, kept by `workspace`, `finding`, `approval`): briefs; IRs with version and status (draft, frozen) and their gates; flows (`CH-n`, mode, phase); code people write; targets.
- **Flow panel**: the phase bar of §2 with the current phase lit and B's two phases shown only for B; the step, `waiting` in words with its act as the one primary button, the next machine step as "Run" (`flow.next`), cancel during a long call, the three numbers.
- **Questions and approvals inbox**: every `waiting.questions` across flows and the `inbox` entries, grouped by who answers; packets to confirm or give a green light to, with their text and one button that sends `waiting.packet`.
- **IR view**: read-only, `ir.read {id, view: "markdown"}` or the YAML; `ir.refs`, `ir.graph`, `ir.views`; findings in the margin; a rename or a change is proposed as a spec flow (`flow.preview`, `flow.start`).
- **Code and diff view**: `file.read` of generated code; the person's edit as a diff, which starts flow B with `flow.start {mode: "code"}`; drift from `drift.check`.
- **Targets and release**: `target.show`, `release.show`, G5 (`gate.run` on `<composition>@<target>`), and the `release` events. G5 is outside the flows.

## 10. A minimal client

**Testing a client.** Start `sherpa serve` with `SHERPA_RECORDING=<file>` so no model is called, on a copy made by `npx tsx scripts/prepare-copy.ts <folder>` (the sample's `Q-1` answered, so nothing parks from 2026-12-24). `--now <ISO>` starts the engine's clock at that instant; it is refused without a recording and on the engine's own sample (0174).

[`scripts/ide-client.ts`](../scripts/ide-client.ts) is a client with no CLI: `IdeClient` speaks the protocol over standard streams or a WebSocket and keeps the events; `flowSequence` runs a flow with the loop of §3 and no list of steps. `test/ide-client.test.ts` drives flow B from a hand edit to `done` with it, every signature over the server.

```
npx tsx scripts/ide-client.ts --root <copy> --change <diff> --target ios --key <key.pub> --intent "<the intent>"
```
