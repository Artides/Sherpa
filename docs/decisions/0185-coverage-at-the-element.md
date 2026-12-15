# 0185: Coverage names the element where a requirement should live, on feature, domain and port files

**Status:** accepted, 2026-12-15 (S2-03, J-2, P-A). Builds on 0184 (what G2's judges find and does not block is a question).

## Decision

- **The place.** The coverage call (`verify-coverage`) answers, besides `covered`, `elements` and `reason`, a `place`: the one element of the files where the requirement is specified, or should be if it is missing; empty when the requirement asks nothing of the parts of the app the files describe.
- **The finding.** A gap is `g2.uncovered:<requirement>:<element>`, at the place when it is an element of the files, else at the file. It is a question for a person (0184) at that element: a place in a required file is asked about that file (`element-not-own`). Its evidence quotes the requirement.
- **The files.** Coverage is asked of feature, domain and port files, for every statement of the brief that is not out of scope. On a domain or port file, a gap with no place (or a place that is no element) is no question: the requirement asks nothing of that file, and the feature's coverage asks it. On a feature, it is a question about the feature, as before.
- **P4 and the gate agree.** P4 counts an open, escalated or upheld coverage question; G2 shows no packet while one is open (0184). A question asked of a person at once is no exhausted round: P8 no longer counts it (nor a guess, 0161).

## Consequences

- The prompt `verify-coverage` changed: the verifier's G0 evidence is stale, and G0 must accept it again before a real run (§8.2). Due at S3-01 (G0 on the Rust engine); no real model ran for S2-03. The G0 case `notes-verifier-labels` now expects `g2.uncovered:R-9:<element>` for its seeded defect (the list's retry action removed) and no other coverage gap.
- Each G2 on a domain or port file asks one coverage call per statement (18 on the sample's brief). The sample's recording is regenerated from the stand-in (`UPDATE_FIXTURES=1`).
- An IDE anchors "R-n not covered" at the element (RQ-25).
