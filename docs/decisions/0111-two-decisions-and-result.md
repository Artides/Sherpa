# 0111 Two decisions: Behavior and Result, one signature each

2026-12-13 · M13 · plan R8, §M13; study m13 §1.2, §3 questions 1, 2, 3.

**Decision.** Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

- Behavior is M8's signed packet (scenarios locked). Result is one packet that names every G2 packet hash, every G3 code hash, the fate of the hand code and the G4 layers that already pass. The person signs its hash once (`signAnswer`, owner or the platform expert of the edited target); the engine then approves each G2 and G3 with the same key, refusing any hash that differs from what was shown, and the Change lists the approvals.
- Result is shown before anything is frozen: every step is staged in a throwaway copy of the project; only its caches and run log (`staged: true`) come back. Applying stages again from the caches (no new model call) and refuses another hash.
- A dependent composition out of range gets a new version at the provider's level (a minor for a minor), its range moved by `link`, and is frozen in the same Result.
- The hand code of a backport is absorbed: its unit starts again from the person's bytes.
- `changeReady` refuses unless every decision's signature holds, the Result was applied, and G4 passes on every composition that holds the IR. At most two decisions on the normal path.

**Limits.** A Result stopped part way keeps what it froze (a freeze is not undone) and is marked not applied; ask for its packet again. A third decision exists only on M8's exception path.

**Confirmed at integration.** The dependent composition gets a minor, not the study's patch: a patch is refused when the vectors change. Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).
