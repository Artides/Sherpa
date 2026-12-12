# 0080 A port's G2 is approved by its port owner only

2026-12-12 · M10 · plan `docs/review/3-piano-rivisto.md` §M10 ("the freeze of the port without an exception packet signed by the `port-owner` is refused"); `docs/m10/study-m10.md` §1.4, question 1. Amends 0046 (who may approve) for G2 on a port, and the signer line of the packet of 0051.

**Context.** Every port is L4: code people write stands behind it, and its G2 packet is an exception packet a policy may never attest (0051, P6 of 0057). The plan wants it signed by who writes the port's modules; in the pilot, the person who writes `StepSensor`. Until now `rolesFor` let any owner approve a port's G2, so an owner who never saw the modules could freeze the contract they must keep.

**Decision.**

- `approvalRolesFor(gate, artifact, portOf)` (`src/core/approvers.ts`): for G2 on a port, the only role is `port-owner:<port>`; for everything else, the roles of `rolesFor`. It is used where an approval is recorded (`recordApproval`) and where one is read (`approvalProblem`), so a record of anyone else on disk is no approval and the port does not freeze. An owner who writes the modules holds the role as well, through a new version of the approvers file.
- The packet says who signs: "the owner of the port, who writes its modules (its port owner in the approvers file)".
- Unchanged: `rolesFor` itself, so who decides an escalated finding on a port (an owner or its port owner, 0052) and who approves its G3 (an owner, the platform expert, or its port owner).
- Records made before M6a and ratified are read as before: the sample's port stays frozen on its ratified approval.

**What was checked** (`test/pilot.test.ts`, on the pilot's port written as a stand-in's answer): the owner of the project, who is not the port's owner, is refused at `gate approve` with the role named, and `ir freeze` does not freeze; the port owner's approval freezes it, and the policy's verdict on it refuses on P6. With the rule taken out the first test fails. The test people: the sample developer is now also `port-owner:notes.note-store`, which the notes flows need.

**Limits.** `approvers simulate` gives the simulated owner the port-owner role of the ports that exist when it runs; in a run from a brief none does yet, so the run signs a second version of the approvers file after `ir write` (the run plan of the study, §5). The rule says who signs, not that they read the modules.

**Rejected.** An owner may sign while nobody holds the port's role: then a project with no port owner freezes its ports without one, which is the case the plan's negative test is about.
