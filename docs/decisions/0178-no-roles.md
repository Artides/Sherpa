# 0178 No roles: any person of the project may give any act

2026-12-15 · branch `sherpa/followup` · S1-01 of `docs/followup/plan.md` (P-C, OD-6; findings C-1, the role half of S-6, C-16, S-8). Supersedes 0080 and the role parts of 0046 and 0052.

**Decision.** People have no roles. `owner`, `platform-expert:<target>` and `port-owner:<ir>` are gone, with every check on them: `rolesFor`, `approvalRolesFor`, `answerRoles`, `changeRoles` and `hasRole` are removed, and so are the role checks of approvals, answers, a finding's decision, the Behavior and Result signatures, the exception decision, hand code (adopt, decide, cap), the G0 baseline, the ratification, the release record and the approvers chain. Any person may give any act; git review judges who did what.

- An approvers file still lists people (when the project signs, 0179). A version of it is signed by a person of the version before (the first, by a person it lists). `roles` in a file written before this decision are read and ignored, so old files still load.
- `waiting.who` is `"person"` or `"machine"`; `"owner"` is gone.
- A port's exception packet no longer says its port owner signs (0080): its reason says who writes its modules, and `signer` is "a person of the project".
- The inbox lists a due question for every person of the approvers file, not only owners.
- 0049's roles are the models' roles (`irReviser`, `implementer`, …): unchanged.

**Why.** The audit found that roles make flows fail half way (C-1: the Result's signer may lack the role its approvals need) and add a separation of duties that the owner chose to leave to git review (P-C).

**Tested.** `test/signing.test.ts` (a file with roles still loads; any listed person signs the next version, a stranger is refused), `test/answers.test.ts`, `test/release.test.ts`, `test/eval.test.ts`, `test/pilot.test.ts` (any person's approval freezes the port); audit tests C-1a and C-1b, with S1-02.

**IDE impact.** `waiting.who` values change, `approvers.list` and `approvers.simulate` lose `roles`, and the IDE's role pre-check disappears. Queued as RQ-09.
