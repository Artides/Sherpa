# 0075 The policy's verdict at G3, Q1–Q8, written in shadow beside the approval

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.7, D-12 (b). Extends 0057 to the code.

**Context.** As 0057 for the IR: before a program attests code a person need not read, it must be seen deciding.

**Decision.**

- **`g3Verdict(inputs, meta)`**, pure; `g3Inputs` gathers what the engine recorded. Each condition `holds`, `fails` or `unmeasured`, with its evidence:
  - Q1: layer 1 of G3 has no error (files current, oracles, trace, build and tests).
  - Q2: no blocking finding of the verifier open, and no risk finding.
  - Q3: not an exception: not high risk, not a port.
  - Q4: no repair: every model unit of the IR passed at its first writing in the last `generate` (`reports/generate-<target>.yaml`); no report: `unmeasured`.
  - Q5: no region changed outside the changed element (`outside`, same report).
  - Q6: the G3 verifier is measured: a G0 case of kind `skill` over its floors in the accepted baseline, its group unchanged (`judgesOf`, as P7).
  - Q7: the IR's G2 verdict did not refuse.
  - Q8: no run stopped on its budget, iterations or time for this IR since its freeze.
- **Verdict** as 0057. Written when G3 has an approval, once per code hash, to `.sherpa/policy/g3/<ir>@<target>-<code12>.yaml`, `shadow: true`, with the approval's ID. **It decides nothing.** api `policyShowG3(root, ir, target?)`.

**What was checked.** Sound inputs attest; each condition spoiled alone fails only that condition and refuses; Q6 unmeasured with no generation report gives `unmeasured` and names both; on the sample an approval at G3 writes one verdict beside it, the gate passes on the person's approval whatever it says, and it is read back by target.

**Limits.** Q3's "hand code" waits for M12; today there is nothing to check, and the evidence says so.
