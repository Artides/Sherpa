# 0102 An optional port is a hook with a contract: a constant default, checked by a program, and its own risk class

2026-12-12 · M14 · plan §5.2, D-15 (b) of `docs/review/4-decisioni.md`; `docs/m14/study-m14.md` §1.2, questions 6 and 7. Amends the port rules of M2 (`port/implementation`, `risk/port`).

> **Amended by 0144 (M16).** The generated app entry, not a host, passes `Default{Port}()` for an optional port with no module on a target.

**Context.** A capability with an observable effect that only one platform offers needs a contract, as any port; but the other platform must still build, and the IR must still say what happens there.

**Decision.**

- `optional: true` on a port (additive). Each operation whose output is not `unit` declares `default: {returns: <CEL>}` or `default: {fails: <error>}`. `returns` is a **constant**: it reads no input, so a pack writes it as a value. The default pushes no event.
- **Checks** (`port/optional-default`): an operation with a result and no default; a default that reads its input; a value that is not of the output type or breaks a postcondition on any call of the contract cases; a `fails` the operation does not declare. `src/core/interpreter/defaults.ts`.
- `port/implementation` does not apply to an optional port: a target may have no module.
- **Risk (D-15 b).** An optional port must be high risk only when its reasons include personal data, concurrency, security or one of the project's `risk.high` classes other than being a port; otherwise any level is accepted. A port that is not optional is high risk, as before. P6 of the policy still counts an optional port as a port (question 6).
- **Packs**, `when: optional`: `Default<Port>.swift` / `.kt`, answering each operation with its default.
- **G3** on a target with no module: no `contract/module`, no contract command; the contract cases are run by the engine on the default's answers (`contract/default`), and the packet says `contract: {default: true, calls}`. On a target with a module, the contract runs on the module as before.

**What was checked.** The sample's port made optional with no Android module passes the checks; each of the five refusals gives `port/optional-default`; the risk class accepts `medium` for `l4-port` and refuses it for `personal-data`, and a port that is not optional still needs `high`. On iOS with no module the plan has `DefaultNoteStore.swift`, G3 layer 1 passes with `contract.default` and no contract command runs.

**Limits.** The composition root still takes every port from the host (0028, 0041): a host on the target without a module passes the default itself. The pilot's "refresh on resume" as an optional port is in `examples/steps` (stream C) and is not written here. The sensitive classes are a constant until a G0 case measures the classification (question 7).
