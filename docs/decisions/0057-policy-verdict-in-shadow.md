# 0057 The policy's verdict, P1–P8, written at freeze in shadow; the probe reads two views

2026-12-12 · M7 · R5 of the bilateral brief; `docs/m7/study-m7.md` §1.3, owner's answer 4. Amends 0015/0016 (freeze records a person's approval) and the probe of M5.

**Context.** The brief wants a program to attest the versions a person need not read, and people to sign the rest. Before a policy decides anything, it must be seen deciding: what it would have said, version by version, beside what the person did.

**Decision.**

- **`src/core/policy.ts`.** `policyInputs` gathers what the engine recorded; `policyVerdict` is a pure function of it. Each condition is `holds`, `fails` or `unmeasured`, with its evidence:
  - P1: G2 layer 1 has no error, and the draft is the end of its recorded chain (0047).
  - P2 (features): every scenario was last written by `scenarioWriter` (the operation log replayed, a lock not counting as a change), is among the scenarios of the packet of the signed approval, and is locked or will be by this freeze. A file of another kind holds it with "has no scenarios".
  - P3 (features): the mutation score is at least `limits.mutationScore` (0.8, owner's answer 4), and no surviving mutant falls in an element changed since the previous frozen version. With no previous version the score alone decides: everything is new, and the rule would ask for 100%. No mutation score: `unmeasured`.
  - P4: no coverage or trace finding open, escalated or upheld; no assumption that the previous frozen version did not have, and no question's default assumed; no fact downgraded to an assumption by the verifier.
  - P5: no blocking finding of the verifier or the probe open.
  - P6: none of the reasons of an exception packet (0051: major, high risk, a port, lowered risk) and no new variance.
  - P7: each judge involved (verifier and probe always, high-risk reviewer when its layer ran, scenario writer when it wrote a scenario) has G0 cases of its kind, measured in the accepted baseline over the floors the cases set, with the model the role runs now and no change to prompts, models or cases since. A role with no case is `unmeasured`; a baseline that does not count, another model or a change G0 has not seen is `fails`.
  - P8: no run stopped on its budget, its iterations or its time for this IR since the previous freeze; no finding escalated after the last round.
- **Verdict**: `refuse` if a condition fails; else `unmeasured` if one cannot be measured; else `attest`. Written at freeze, from the draft as G2 passed it, to `.sherpa/policy/<ir>-<version>.yaml`, with `shadow: true` and the approval it sits beside. **It decides nothing**: the freeze happens on the person's approval as before. `sherpa policy show <ir> [--version]`, RPC `policy.show`.
- G2's result carries `signals` (downgraded facts, assumed defaults, the mutation score and survivors) for the verdict: they are not shown to the approver and are not part of the packet's hash.
- **The probe's two readings read two views**: the first the YAML, the second its Markdown projection (`.sherpa/views/<file>.md`) in place of the file under review; the files it requires stay YAML. Disagreement between the readings is still the ambiguity finding. The probe's prompt says the file may come in either view.

**What was checked.** A version every condition holds for is attested; for each of P1–P8 one input spoiled makes only that condition fail and the verdict refuse; with no G0 case for a judge and no mutation score together, the verdict is `unmeasured` and names both. The flow from the brief writes a verdict for each of the four files: on the feature P1 and P2 hold, P7 fails because the sample's baseline predates the prompts of M7; the port fails P6. The second reading of the probe gets the Markdown view and not the YAML.

**Limits.** P2's "shown" reads the scenario IDs in the packet's references, not what the person read. P4 compares assumptions by their statement. P7 compares groups of the fingerprint, not one role's prompt: any prompt change makes every judge drift until G0 is run and accepted again. The sample's baseline is in that state now; step 4 adds the scenario writer's case and a new baseline needs the owner's acceptance.
