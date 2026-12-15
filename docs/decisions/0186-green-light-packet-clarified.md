# 0186: The green light's packet says what was clarified, where each answer came from, and what no judge read

**Status:** accepted, 2026-12-15 (S2-04, P-A, J-15 reshaped, C-10, S-5). Builds on 0183 (one green light), 0184 (judges' questions).

## Decision

- **The object** (`ResultObject`, hashed and kept with the flow, S1-12) gains two parts, computed when it is staged:
  - `clarified`: what was asked during iteration and answered, in the order a person met it. Each item is `{by, question, answer, provenance, ref}`:
    - the interview: each interviewer question and the developer's answer that follows (an incremental interview's turns too);
    - the flow's own questions (the reader's, a divergence's, an exception's);
    - the questions of the flow's brief and of the reviser on its drafts, answered in the decision log, or taken as a default;
    - the judges' questions on the drafts a person answered (0160, 0184): kept as the IR says, or changed.
  - `unread`: per file the green light freezes, the elements with no origin (no judge traced them) and whether it is a composition (no judge reads one).
- **Provenance** is one of: a person's answer; a statement of the brief; a team rule; a convention; the decision log; a pack; a program's check; the default taken as an assumption. A judge's question kept with "answered by …" takes its provenance from what the reason names (`TR-n`, `D-n`, `R-n`/`G-n`/`N-n`/`X-n`, `C-n`, "pack"); a reviser's or brief's question closed in the log names its entry, or the convention born from it.
- **The text**, in this order: what the change does; what was clarified; what the green light does (freezes, generation, the programs after it); the policy; what no judge read; the references. It passes `packet/language`: a judge's question, which names elements, is said as "a reviewer of the specification asked about one of its parts", and its ID is in the references.
- **No open question.** Staging the packet and giving the green light refuse (`packet/open-question`, exit 5) while the flow has one: a question of its brief or of the reviser on its drafts, a judge's question on them, or a question of the flow. At `ready`, `flow.status` shows the reviser's and the brief's questions first, then the judges'.

## Limits

- The evaluator's verdict (S2-06) is the policy's for now.
- Decision IDs are matched across logs by ID; two logs with the same `D-n` would be confused (one log per brief in the sample).
