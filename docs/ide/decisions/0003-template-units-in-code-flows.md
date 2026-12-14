# 0003: Template- and data-written units may be edited for a code flow; not adopted as hand code

**Status:** accepted, 2026-12-14 (I0), pending the owner's review in the I0 stop.

## Context

Plan 7.6 says template- and data-written units and every test are "not editable by hand", and asks to check first whether
a code flow refuses an edit of a template unit. Checked: nothing in `src/core/backport/` or `src/core/change/` refuses it,
and the token rung (`src/core/change/token.ts`) works precisely by reading a design token's new value back from files a
pack writes from templates. I5 must prove "a token-value edit takes the token route". Only `hand.adopt`, `hand.declare` and
`hand.decide` refuse such units (`adoptable`, `src/core/hand/hand.ts:37`).

## Decision

- The editor lets the person edit any generated unit for a **code flow** (after the drift warning of 7.6), and lets the
  engine's answer to `flow.start` and the flow stand.
- **Adopt**, **Declare** and the hand-code acts are disabled on template-, data-written and test units, with the engine's
  reason ("a template, data or test change goes through the IR or the pack").
- Tests remain not editable: no rung of flow B takes a test edit, and a test is the IR's.

## Alternatives refused

- **Lock template units** as the plan's first rule says: it would make the token rung unreachable from the IDE.
