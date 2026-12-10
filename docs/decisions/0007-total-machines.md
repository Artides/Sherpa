# 0007 How a machine is total

2026-12-10 · proposed at M0

- Every pair of non-terminal state and event is either the `from` and `event` of a transition or listed in `ignored` with a rationale. `ignored` groups states and events so that the rationale is written once.
- A terminal state ignores every event without listing them.
- Transitions with the same state and event are tried in document order. The last of such a group has no guard, so one always applies. A group whose last transition has a guard fails G2.
- A machine is pure: a transition assigns view-state fields and returns effects (`run` a use case, `navigate` a route). The result of a use case comes back as an event.
- Entry effects exist on states, so that a screen can start work when it opens without a synthetic "appeared" event.

Rejected: an implicit "ignore what is not handled" (the brief requires the explicit form); hierarchical or parallel states (not needed by the sample; a question for later).
