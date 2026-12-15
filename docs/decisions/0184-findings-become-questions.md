# 0184: What G2's judges find and does not block is a question for a person during iteration

**Status:** accepted, 2026-12-15 (S2-02, P-A, OD-7 via P-A). Builds on 0160/0161 (a guess goes to a person), 0177 (`advisoryWhy`), 0183 (one green light).

## Decision

A finding of G2 that does not block (advice by design: fact, coverage, trace; evidence a program did not find; an element of a required file; a judge no G0 case measures) is no longer shown as advice in a packet. It is **a question for a person**, asked during iteration, before the green light.

- **The finding.** `mergeFindings` escalates it at once, as a guess (0161), and keeps its severity `advisory`. It carries `ask {about, proposed}`:
  - `about`: the file whose element it names. The reviewed file, or a required file when the element is not the reviewed file's own (`element-not-own`).
  - `proposed`: what the engine proposes. `change` when a program found the evidence, else `keep`. A proposal only: the person answers.
- **The gate.** A finding asked of a person and not answered makes its layer `needs-human`. A layer that only asks does not stop G2: the later layers run, so one review asks every question at once. After the layers, G2 ends on its green-light layer, `needs-human`, with no packet, while any question is open. A finding a person had changed (upheld) that the judge still raises blocks (`fail`).
- **The answers.** `finding.decide`, an ordinary recorded act (P-D):
  - keep the IR: `dismiss`, the reason starting with "answered by" (as for a guess);
  - change it: `uphold`, the reason saying what to change.
  An answer holds while the element is as it was (its hash). Each answer is appended to `.sherpa/calibration/findings.yaml` (judge, check, `advisoryWhy`, `verified`, proposed, answer), for the judges' calibration (E2, S3-02).
- **The flow.** `flow.status`, at `ready` (before the green-light packet): the open questions of G2 on the flow's drafts are `waiting {what: "answer", act: "finding.decide", questions}`. Each question names its gate and file, the file it is about, and the judge, check, element, evidence and `advisoryWhy` (`judged`); `default` is the proposed answer. A "change" sends the flow to `revise` (from `ready`, the flow goes back to `revised` first), then Verify.
- **Verify** blocks with `g2/asked-change` while a change a person asked for is not in the draft (the judge still raises it). The reviser's attempts bound the loop: past them the flow waits for a person (`unblock`), as for any Verify that blocks.
- **Dedupe.** Flags of one ID are one finding: the blocking one wins, else the first; `merged` counts the rest.

## Scope and limits

- G2 only. What G1 and G3 judges find and does not block stays advice, as before.
- A "change" on a question about a required file is not routed to that file: the reviewed file's reviser cannot change another file, so Verify blocks, says which file it is about, and the flow waits for a person past the reviser's attempts. Routing it to a flow on that file is open (S2 report).
- No noise control yet: every finding is asked (P-E). E2 (S3-02) measures how many questions a file gets and how many are false on sound files.
- The prompts are unchanged: no G0 run is due for S2-02.

## Consequences

- An IDE answers `finding.decide` waits (RQ-25): two answers, the proposed one first; the inbox groups the questions by the file they are about.
- The judges harness and the G2 tests read questions where they read advice.
