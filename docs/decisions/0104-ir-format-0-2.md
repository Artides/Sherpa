# 0104 IR format 0.2: what the streams added, and the 0.1 files read as they are

2026-12-12 · integration · M14 question 1 (`docs/m14/study-m14.md` §3), decision 0103. The owner chose the option below.

**Context.** The streams added only optional fields to the IR schema (M10's optional ports and interview, M12's hand records, M14's view and hook fields), as `docs/parallel.md` asks, and they left the version at 0.1 for the integrator to bump once. A bump that rewrote `sherpa: "0.1"` would make every frozen file a new version, which would have to be approved again. On the sample that waits for real keys: the simulated signer is never used on it.

**Decision.**

- The schemas are 0.2 (`sherpa://schemas/ir/0.2/…`). The `sherpa` field accepts `"0.1"` and `"0.2"`: a 0.1 file is a valid 0.2 file, because nothing was removed or made required.
- A file is written at 0.2 when it is new (the writer's prompt says so) or when it gets its next version (`ir bump` sets it, `IR_FORMAT`). A frozen file keeps its version, its bytes and its signatures.
- The format version is how a file is written, not what it says. The seed of the random walks reads every file as written at 0.1, so a file moved to 0.2 keeps its walks, its tests and the hashes of its code, and the seeds of the 0.1 files do not move.

**Consequences.**
- The writer's prompt changed, so G0 is accepted again on a copy.
- Moving to 0.2 changes a file's IR hash (as a new version does), but not its walks or its generated tests.
- A future format that removes or narrows a field needs a migration and is a different decision.
