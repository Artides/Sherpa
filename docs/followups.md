# Follow-ups left open on purpose

## Real signatures (decided 2026-12-12, after M6b)

The owner asked to finish the implementation without dealing with keys now, and to settle signatures as a final follow-up.

Until then:

- Every run that needs an approval or a signed answer happens **on a copy** of the sample, with `sherpa approvers simulate`: a throwaway key in the settings directory, one person `simulated-owner` with every role. Each record it signs says `by: simulated-owner`. Never on `examples/notes` in the repository, never committed.
- The signing code (M6a, M6b) stays as it is and is tested with generated keys.

What the follow-up must settle (see the discussion of 2026-12-12):

1. How a person gets a key with no SSH work: the engine makes and keeps it (`approvers init`), or a key in the Mac's Secure Enclave behind Touch ID (e.g. Secretive), which is the only form that stops an agent on the same machine from signing in the owner's name.
2. Whether a one-person project may run with no signature at all ("solo" mode), and what the policy of M7 may then attest.
3. Then, on the repository's sample: the approvers file, `approvals ratify`, `sherpa eval --accept` (G0 with real models), G3 given again on both targets (needs real model calls: the verifier and the port's risk review), and `Q-1` of the brief answered (it parks the sample from 2026-12-24 otherwise).
4. Which records signed by `simulated-owner` exist anywhere, so none is mistaken for a person's.
