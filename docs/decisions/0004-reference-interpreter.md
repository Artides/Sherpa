# 0004 The core contains a reference interpreter

2026-12-10 · accepted (owner, in session)

From M1 the core runs scenarios itself: it enters a screen, applies events to its state machine, evaluates guards, assignments and derived fields in CEL, runs use-case steps against scripted port answers, follows routes, and records after each step the screen, the state, the view-state and the visible nodes. Those records are the test vectors frozen with the IR.

Why: CEL evaluates expressions, not machines. Without an interpreter the expected states in a vector would be written by a person or a model and checked by nothing.

Consequences: the semantics of the IR is this interpreter and must be small enough to read; G4 parity compares both targets with its vectors, not with each other.

Scripted ports: a scenario lists the answers of each port operation in call order. A call with no answer left fails the scenario, and so does an answer never used. Rejected: fakes derived from postconditions (needs a solver); "the last answer repeats" (hides calls nobody intended).
