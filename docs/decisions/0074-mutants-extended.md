# 0074 Mutants on visibility, enablement and error mappings; equivalent mutants declared and checked

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.6. Amends the mutation layer of G2 (M5) and P3 of 0057.

**Context.** The mutants of M5 change guards, targets, checks and calls. What a screen shows, what it lets a user do, and which error a failure becomes were not mutated. Some mutants cannot be seen by any scenario; counting them makes the score lie.

**Decision.**

- **New mutants**: `negateVisible` and `dropVisible` on a node's `visibleWhen`; `negateEnabled` on `enabledWhen`; `swapError` on a check's or an apply's `else` and on each mapping of a call's `errors`, to another error of the use case.
- **`negateEnabled` is unobservable** by the scenarios as they are written (a scenario acts on what it sees; it does not try a disabled control): reported, kept out of the score (`unobservable`), and skipped by the walks' self-test.
- **Equivalent mutants** are declared in `.sherpa/mutants/<ir>.yaml` (`{ir, version, equivalent: [{mutant, reason, by}]}`), by a person in M9. A declaration is checked by program: `counterexampleOf` runs the random walks of both versions and returns the first walk that tells them apart; a declared mutant a walk tells apart is a survivor with that walk as its counterexample. Declared and unrefuted mutants are left out of the score and named in the packet ("Left out of that share").
- The score is caught over `total − invalid − equivalent − unobservable`.

**What was checked.** On the sample: 87 mutants, 78 caught, 0.897, 8 unobservable; a declared equivalent is left out and named in the packet; a false declaration gets a counterexample; the packet's words for each new mutant pass its lint.

**Limits.** Who proposes a declaration (the plan's AI proposal) is deferred to M13's Change (study, question 4). The numbers in the tests of G2 changed with the new mutants.
