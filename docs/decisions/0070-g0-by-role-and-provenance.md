# 0070 G0 by role: a group per role in the fingerprint, a real call of a role G0 has not measured refused; where a file came from in the lock (D3)

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.1–1.2. Amends 0032 (the fingerprint of G0), 0057 (P7) and the lock of M6a.

**Context.** The seven groups of 0032 drift together: a change of one prompt made every judge drift (0057, limits). The plan's D3 asks that what changes how a model answers, its effort and the provider, is in the fingerprint, and that a generated file says which role, effort, provider and prompt wrote it.

**Decision.**

- **A group per role**, `role:<name>`, beside the seven: the hash of the role's model, `effort`, `maxTokens` and provider (the role's or the configuration's), of the text of the prompts it uses (`ROLE_PROMPTS`; a test asks that every file in `prompts/` belongs to a role), and of the G0 cases that measure it (`CASE_ROLES`). `runEval` returns the groups, `acceptEval` signs them into the baseline (`roles:`), `changedSince` names `role:<name>` for each that differs. A baseline without `roles` (made before M9) is compared by the seven groups only.
- **`blockedRoles(root)`**: a role is blocked by a change of its own group, or of a shared group that reaches it (schemas, profiles and rules reach every role; packs reach the implementers and the verifier); with no baseline or a baseline that does not count, every role. A baseline without `roles` blocks every role whose model, effort or provider it cannot vouch for: all of them.
- **The runner refuses** a call of a blocked role with the stop `g0-blocked`, after its cache (an answer on record is not a new measurement), and only for a provider made by `providerResolver`: the stand-ins and recordings of tests are never bound. P7 reads the same function, so a judge is drifted only when its own group or a shared one changed.
- **Provenance in the lock**: a unit a model wrote records `effort`, `provider` and `promptHash` (the hash of the call's system and messages). None enters a key or a hash: a change of effort does not make a unit stale, G0 refuses the role instead. A unit kept as current keeps its lock `input` (it was rewritten to the plan key before, so every `generate` changed every lock).

**What was checked.** A change of one role's effort names only that role's group and blocks only that role; a provider change blocks every role; a pack change blocks the implementers and the verifier; a baseline without groups blocks all; the runner stops a blocked call through a configured provider and logs `g0-blocked`, and a test provider is not bound; P7 fails a judge whose group changed; the lock holds `effort`, `provider` and `promptHash`, and units stay current after an effort change.

**Limits.** The sample's baseline was accepted before M9: it has no `roles`, so every real call is refused until an owner runs G0 and accepts it. `promptHash` hashes the request as sent, so it changes with the file it carries; it says which prompt text wrote the file, it is not a key.
