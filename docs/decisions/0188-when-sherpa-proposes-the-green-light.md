# 0188: Sherpa proposes the green light only when it is ready; what the evaluator could not confirm is asked first

**Status:** accepted, 2026-12-15 (S2-06, P-E, OD-18, P-A). Builds on 0184 (judges' questions), 0186 (no open question at the packet), 0187.

## Decision

- **`greenLightReady`** (`src/core/change/ready.ts`) holds when:
  - no question is open on the flow (0186);
  - Verify passed on its drafts;
  - every deterministic layer of G2 passed (the packet was staged: G2 waited only for a person);
  - every judge's finding was a question a person answered (0184);
  - the high-confidence criterion holds.
- **The criterion is conservative** until the independent evaluator exists (S4-11) and the criterion is measured (S5-06): the policy, in shadow, has no failing condition other than "not measured", or a person said that what it could not confirm is intended. The policy never approves (P-E): it only makes sherpa ask more.
- **What it could not confirm is a question.** After the packet is staged, each condition of the policy that fails on an IR of the flow, and that no person answered, becomes a question of the flow (`by: evaluator`, `E-n`): "The evaluator could not confirm that … on <IR>. Is it intended?". Until they are answered the flow waits with `why`: "the green light is not proposed yet: …", and no packet waits, so `flow.greenLight` is refused. Answers:
  - `yes`: it is intended. Asked once per condition, IR and version.
  - `no`: the specification changes. Once every question of the packet is answered, each `no` becomes a finding a person upheld on the draft (`g2.evaluator:<CH>:<E-n>`); the reviser makes it and Verify checks it.
  The packet is then staged again, so that what the person answered is in its "What was clarified".
- **The proposed default is `yes`.** The policy is in shadow and its conditions are not measured against people yet; the question is what makes the person look.
- **P2 reads what was shown** since 0183: a scenario a person confirmed in the flow's rounds, or one unchanged since the previous frozen version, counts as shown. Before, P2 looked only for a signed packet, which flows no longer make, so it failed on every flow.

## Limits

- On the sample, P3 (the mutation score) and P7 (the judges, not measured over their floor since the verifier's prompt changed at S2-03; G0 accepts it again at S3-01) fail. So every spec flow on the sample asks about them until then.
- The failing conditions are read from the staged packet's words (`<id> <title>`, "(not measured)"), not from a structured field.
