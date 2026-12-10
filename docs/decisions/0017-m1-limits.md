# 0017 What M1 does without

2026-12-10 · proposed at M1

- **Packs.** The probe of G2 layer 3 reads the IR with each target's pack, and real packs arrive with M2 and M3. Tests and the demo use stub packs (`test/fixtures/packs`). In `examples/notes` itself, which has no pack, `sherpa ir check` reports `ladder/lowering` twice for the two routes that use the motion profile. That is the correct answer today.
- **Recorded answers.** `examples/notes/fixtures/recording.yaml` is written by `test/support/stand-in.ts`, not by a model. The stand-in answers what a careful model would: the brief and the IR files of the sample, no finding, and for the probe the interpreter's own records. The flow, the gates and their negative cases are proved; the quality of prompts with real models is not.
- **Coverage.** The verifier checks that each requirement of the brief is covered only on feature IRs, with the IRs they require beside them.
- **Documentation tool.** The spec author has no tool to fetch documentation. A citation is checked against a snapshot file by hash (`sherpa` computes it), and its excerpt must be in the snapshot.
- **G0 and G2 layer 4** are not built. Layer 4 reports `stub`, and for a high-risk file the approver's packet says the risk review did not run.
