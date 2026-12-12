# 0101 A neutral hook is declared in the IR, attached in a closed vocabulary, and proven to change no observation

2026-12-12 · M14 · plan §5.2 and §M14, brief "Hooks"; `docs/m14/study-m14.md` §1.3, question 4. New element kind; extends `l0/platform-name`.

**Context.** One platform sometimes wants a refinement the other does not: a spring on a button, a warm-up before a list. Without a place for it, it is either a hand edit (drift) or a unit people own with reason `neutral` (M12's rung 4). A free partial class would be a second source of truth, and Kotlin has none.

**Decision.**

- **In the IR** (feature, additive): `hooks: [{id, title, description, at, purpose, reason}]`. `at` is `{screen, node}` or `{screen, on}` with `on` in `appear`, `disappear`, `foreground`, `background`; `purpose` is `visual`, `animation`, `accessibility` or `performance`; `reason` says why the IR cannot say it. `hook/at` when the screen or the node does not exist; IDs unique as every element's.
- **`l0/platform-name` on hooks.** Their text fields were already read. Their ID is now split into words and each compared, ignoring case, with the platform words (`swiftui`, `uikit`, `compose`, `android`, …), and with the packs' `names` on the joined words: `swiftuiSaveBounce` and `composeListWarmUp` are refused.
- **In the packs**, under `when: hasHooks`: `Hooks.swift` / `Hooks.kt`, a registry with one empty default per hook, whose only argument is a context (hook, screen, node, moment): no model, no state, no way to send an event. The view of a screen with hooks gets them in its slice and the guide `skills/hooks.md` in its inputs; a screen without hooks keeps its key. Hook IDs join the screen view's trace.
- **The pack section `hooks`**: the folder of bodies (`native/{target}/hooks/{Module}`), the import allowlist, the patterns that reach the state holder. And the adapter command `testHooks`: the tests with the bodies installed.
- **G3**, before any tool: a body file that is not named after a declared hook is `hook/undeclared`; an import off the allowlist `hook/import`; a line that reaches the state holder `hook/state`. After the tests, when bodies exist: `testHooks` runs and every `SHERPA-OBSERVED` and `SHERPA-VIEW` line must equal the default run's (`hook/observation`, naming the step and what appeared or went); no `testHooks` command is `hook/adapter`. The bodies' hash enters G3's code hash (and `codeHashOf`, so G4 and the metrics see it): an approval is bound to them.
- Review: the pack's verifier only; no risk review (plan §5.2).

**What was checked.** The negative tests of §M14: a body with no declaration fails G3; an import outside the allowlist and an access to the state holder are refused; a platform name in a hook's description, reason or ID is `l0/platform-name`; a body whose run hides the save button, or changes the state a step shows, is `hook/observation`. A faithful body passes, `testHooks` ran, and changing the body changes the code hash.

**Limits.** How bodies are compiled into the test run and installed by the host is not built: it needs a build (question 4). The engine's contract is the command and the lines it prints. Static reading is by pattern: a body can reach state through a path no pattern names; the identical observations are what catches that, on the steps the scenarios visit. M12 and M13 (the ladder's rung 1, `platform-only`) are to point at hooks; they are not changed here.
