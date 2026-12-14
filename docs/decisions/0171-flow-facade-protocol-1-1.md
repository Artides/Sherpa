# 0171 The flow facade, and protocol 1.1.0

2026-12-13 · stream `s/flows` · extends 0120 (the protocol) and 0122 (versions).

**Decision.** Taken by the lead, to be reviewed by the owner.

- **A thin facade over the record**, renaming nothing underneath: `src/core/flow/flow.ts`. `flow.start {mode: create|spec|code, …}` replaces `change.open` and `change.start` for a person; `flow.status {id}` gives `{id, mode, flow, entry, phase, step, waiting, next, change, behind?, count}`; `flow.next {id}` runs the one next machine step and gives the status after it, and runs nothing while a person must act. The record is named `change` in the status, so a 1.0 client of `change.status` reads it where it did.
- **The person acts** with `flow.answer` (the interviewer's question, `T-n`, or the diff reader's), `flow.intent`, `flow.approve` (the brief at G1, the Behavior packet, the Result: by what the flow waits for, over the hash `waiting.packet` showed; another hash is refused), `flow.resolve`, `flow.decide`, `flow.rebase`, and `question.close` for a question about a draft. `flow.show`, `flow.cost`, `flow.count` read.
- **`waiting`** is `{who: person|owner, what, act, subject?, approve?, packet?, questions?, why?}`. `questions` is the shared seam with the stream on G2 (`s/judges-calibration`): `{id, by, question, options?, default?, about?}`, which that stream fills with its open guesses (0160). Its own methods take `question.*`, `finding.*` or `gate.*`, never `flow.*` or `change.*`.
- **The machine steps stay public** as advanced methods with the names they had: `flow.open`, `flow.read`, `flow.scenarios`, `flow.packet`, `flow.behavior`, `flow.revise`, `flow.check`, `flow.verify`, `flow.resultPacket`, `flow.result`, `flow.ready`.
- **`ir.edit {id, operations}`**: a person's direct edit of a draft, the reviser's operations applied all or none and recorded as the person's (`by: edit`); a frozen IR is refused.
- **Protocol 1.1.0**, a minor version: methods and result fields added, nothing removed. `change.*` stay one version as deprecated aliases: each is `flow.<step>` with the same run, marked `deprecated: true` and `replacedBy` in `rpc.describe` and "deprecated" in `docs/protocol.md`. `change.start` keeps its 1.0 run, whose `intent` is the one line a Change comes with (in `flow.start` a Spec flow's intent is recorded and signed). The reserved parameter `change` stays reserved. The test that maps the CLI's usage to the methods checks that every alias names a flow method with the same run.
- **CLI.** `sherpa flow create|spec|code …`, `sherpa flow status|next|answer|approve <CH-n>`, and every other step as `sherpa flow <step>`. `sherpa change …` runs as before and says on standard error that it is deprecated. `scripts/change.ts`, `scripts/e1.sh` and `e1 table` keep working through it.
- **`scripts/ide-client.ts`** drives a flow by `flow.status` and `flow.next`, with no list of steps: the order is the engine's.

**Limits.** No `flow` event (0170, question 10). Deprecated aliases go in the next minor version after the IDE moves.
