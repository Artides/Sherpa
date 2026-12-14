# 0036 What M4 leaves open

2026-12-11 · proposed at M4

- **The verifier misses seeded defects.** In the real eval run of 2026-12-11 the verifier found neither of the two TR-2 violations seeded into the feature (recall 0), though it had found each of them once in earlier real runs of G2. One reading per rule by a cheap model is not a reliable gate layer. The case now asks for recall 0.5, so G0 fails with the pinned verifier until that changes; no baseline is accepted.
- **The spec side is real only in part.** `notes.feature` 0.2.0 and `notes.app` 0.2.0 passed G2 with the real verifier and probe. The interviewer and the IR writer were never called for real: the brief, the first IR files, and the frozen `notes.domain` and `notes.note-store` 0.1.0 are still the stand-in's.
- **No runnable app.** The composition gives a root and end-to-end tests. No Xcode project, no Android activity, nothing ran on a simulator screen, an emulator or a device.
- **End-to-end tests script the ports.** They prove wiring and flow through the root, not the store people wrote.
- **High-risk review** (G2 layer 4, G3 layer 3) is still a stub that says so.
- **G0 is not automatic.** Only a changed model ID is refused without an eval run; a changed prompt, pack or rule is reported by `sherpa eval --check` and stops nothing. There is no CI.
- **Approvals of the sample.** G2 approvals and the one dismissed finding are by the fixture persona "sample developer". No G3 approval is recorded, so G4 stops at its last layer.
- **A failing check outside the IR being generated** still spends that IR's model attempts (seen once: five attempts, two by the escalation model).
- **Local models.** No adapter is built; `registerProvider` is the way in.
