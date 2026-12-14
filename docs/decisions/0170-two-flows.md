# 0170 Two flows; the Change is the session record underneath

2026-12-13 · stream `s/flows` · supersedes the user-visible part of 0110–0114 (the Change as something a person starts, steps through and names); their engine part stands.

> **Amended, by what the code does (2026-12-14, `docs/sherpa.md` Appendix A, items 16 and 26).** "Every guess to a person" holds for the guesses of G2's probe (`g2.guess`, 0161); the other judges' findings follow the ordinary rule. "Two decisions" for a creation is what is expected, not a check: the engine does not cap a flow's decisions, and a question, a guess or an exception packet adds more.

**Decision.** The owner's: a person sees two linear flows, and "the Change" is no longer a concept the user sees. Built by the stream's lead after two architects' reviews (engine and surface), both of which found it feasible.

- **Flow A, specification to code.** Used the first time and for every later change. It enters by an interview (a new app; or a new feature of an existing app, 0172), a typed intent on a frozen feature, or a person's direct edit of the IR. Then G1 when the brief changed, G2 (Verify, and every guess to a person, 0160), one Result (the freezes, the native code of both targets, G3), and G4.
- **Flow B, code to specification to code.** A diff of one target's code: the token rung, else M8's backport (0060–0064), to an updated IR; then the same G2, Result and G4, with the code of both targets written again.
- **The record stays underneath**, as the session record common to A and B: `.sherpa/changes/CH-n.yaml`, IDs `CH-n`, its base, `behind` and rebase, cancellation, the three numbers. Fields added: `mode` takes `create` beside `spec` and `code`; `entry` (`interview`, `interview-delta`, `ir-edit`, `intent`, `diff`); `irs` (the files the flow makes or changes, in the order they freeze); `brief`; `g1` (the brief's approval, a decision of the flow); `asked` (the packet staged for a signature); `steps` (the machine steps done).
- **The phase spine.** `interview`, `brief`, `g1`, `diff`, `backport`, `ir`, `g2`, `freeze`, `generate`, `g3`, `g4`, `done`; `diff` and `backport` are B's. `flow.status` computes the phase, the step, who must act and the next machine step from the record and the project's files; nothing new is stored for it but `asked` and `steps`.
- **A direct IR edit** is a draft made with the engine's operations (`ir bump`, then the new `ir edit`, recorded as the person's), so the draft stays the end of its recorded chain (0047). Its flow starts at `g2`: Verify, then the Result. It asks no Behavior signature: the person wrote the IR, and the Result packet carries G2's behavior packet of the draft.
- **One signature per Result, unchanged.** A creation goes through the record and the Result like any flow: the Result freezes every draft of `irs` in order, generates both targets and approves every G3 with one signature (on the test sample: 4 G2 and 8 G3 approvals). A creation has two decisions: the brief at G1 and the Result.
- **`behind` unchanged.** A creation's base is what is frozen when it starts (nothing, for a new app); its own freezes are its work (`made`), not a move of the base. Falling behind also voids a packet staged for a signature (`asked`).
- **Backport before the checks stays refused**, and C2 still blocks (0062, 0063): flow B reaches `g2` only from `ready`, `neutral` or `token`.

**Taken by the lead, to be reviewed by the owner** (the architects' open questions, each the recommended option; none was contradicted by the code):
1. Creation goes through the record and the Result, with the base of what is frozen at its start (empty for a new app).
2. Verify kept (0113): deterministic and blocking, and shown in the Result packet that approves G2 (`verify` in the object the person signs, a line in its words).
3. Hand code is absorbed in a backport (M13 §1.5): unchanged.
4. The token and platform-only rungs are B's routes, taken inside `flow.next` (`token` goes straight to the Result packet; a neutral backport to its packet with the fate the person gives `flow.next`, set aside when none).
5. One brief per app, its transcripts a chain merged by code (0172).
6. G5 stays outside A: a flow never writes the release record (0142) and ends at G4.
7. Protocol 1.1.0 with `change.*` as aliases (0171).
8. The prefix is `flow`.
9. The machine steps stay public, as advanced `flow.<step>` methods.
10. No `flow` event until the IDE asks for one.

**Limits.** A creation is one app at a time. A flow does not merge its branch nor remove its worktree. Verify on several drafts sets aside `freeze/provider` on a draft whose provider is a draft of the same flow: the Result freezes the provider first.
