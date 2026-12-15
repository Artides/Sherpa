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

## The IDE on the device: emulators and a phone companion (decided 2026-12-15, well after Stream I)

The owner asked to keep two ideas for the IDE, seen in agent environments of the time (orca.dev), as a follow-up well after Stream I of `docs/followup/plan.md`. Neither is in the plan or in Stream I; neither changes the engine's design.

1. **Drive the iOS Simulator and the Android emulator from the IDE.** Run the generated app of a target on its simulator or emulator, take it to a screen of the IR, and replay a scenario's steps on it, so a person sees the behaviour the IR and the interpreter's vectors describe on the real app. What it must settle: which steps a person or an agent may drive (taps, typing) and how they map to the IR's actions; how a run on a device is told apart from the program checks of G3/G4 (a person's look, never a verdict); the platform tools it needs (Xcode's `simctl`, the Android SDK's `emulator` and `adb`) and how the IDE finds them.
2. **A phone companion for the person's acts.** Answer the engine's questions and give the green light from a phone, with the inbox and the green-light packet shown as the IDE shows them. What it must settle: how the phone reaches a `sherpa serve` that accepts acts only from loopback today (`capabilities.acts: local`); that an act from the phone is bound to the hash of the packet the phone showed (S1-12); and, in a project that signs, where the key is (never on the wire, 0123).
