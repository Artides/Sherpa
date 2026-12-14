# 0173 The owner's decisions of 14 December: principles P-A…P-G, OD-1…OD-31, T1…T9

2026-12-14 · branch `sherpa/followup` · records the answers in `docs/followup/plan.md` §9 and its top table; supersedes, where they differ, the parts of 0160, 0165, 0170 and 0171 named below.

**Decision.** Taken by the owner (William), 2026-12-14. This file records them so code and commits can cite one number; `docs/followup/plan.md` §9 keeps each question, the options and the full answer.

**Principles (plan §2.1).**
- **P-A, one human green light** per flow (per attempt), at the spec→code boundary, proposed only when the spec is high-confidence. Judge findings that cannot be settled become questions during the iteration before it. After it only program gates decide; a failure returns the flow to iteration. Answers, intents and confirmations before it are recorded answers, not approvals. Release (G5) keeps its own act (T1). Replaces the several signatures of 0170/0171 and the per-element acknowledgement of 11 December.
- **P-B, everything is resumable** after a crash, a kill or a request, with no lost, duplicated or half-written work; every long step has a kill-mid-step test.
- **P-C, no roles.** Anyone with access to the repository may act; git review judges. `owner`, `platform-expert` and `port-owner` and every role check go (OD-6), including the L4 port-owner sign-off of 0080 (T4).
- **P-D, signatures optional.** An approval is a recorded act bound to the packet hash, committed, its author the git identity; SSH signing is an opt-in project option, with no silent default key (OD-10).
- **P-E, an independent evaluator** (another Claude tier in a clean context for now, T7) decides when sherpa proposes the green light; the policy never approves and becomes the measured criterion (OD-18).
- **P-F, model tiers** (top / balanced / low) per gate and role, mapped to models by the developer (OD-12).
- **P-G, cross-platform resolution before an exception**; `close` reverts the draft and `park` is a real resumable state (OD-15).

**Operational answers.**
- OD-1 experiments on the owner's subscription (`claude-code`), no API key, no batch, spend recorded; T6 a standing go-ahead for measurement and improvement runs, on copies only.
- OD-2, T8 the seeded suite stays outside the repository (`~/Projects/sherpa-blind/`), grows to ~150 defects and ≥ 30 independent sound files; held-out cases are count-only.
- OD-4, T3 measure on a copy with the approved freeze (0165); `--now` for tests; `Q-1` of the sample is answered with its default, "No, archived notes are not shown anywhere."; the real freeze in S5-08, and the session never gives the sample's green light (T4).
- OD-5 `flow.status` is a pure read. OD-8 packet text persisted per hash. OD-9 an indistinguishable intent becomes a question. OD-11 no default spend cap; cumulative cost visible. OD-13 macOS only. OD-16 the IDE is not used before Stream I. OD-17 one merge, by the owner, after S6. OD-19 the small defaults (`--allow-env`, gc 30 d / 2 GB and 90 d, profiles in G0's fingerprint, an e-mail allowlist).
- T2 hand code the model would rewrite becomes a question back to iteration. T9 the user never edits the IR; rename and quick-fixes become spec flows.
- The Rust rewrite: OD-20 two complementary tools, engine standalone, IDE depends on it one way; OD-21 a shared `sherpa-protocol` crate from Stream I; OD-22 `sherpa pack-tool` in Rust in S5-08; OD-23 the sample embedded in the binary for G0; OD-24 UUIDv7 record IDs; OD-25 the four moves; OD-27 the effort envelope with stops at R2, R5, R8, R9; OD-28 code-point order.
- OD-29 the order: S0 → S1 → S2 → S7 (R0…R9) → S3 → S4 → S5 → S6 → Stream I; S0–S2 and R0 in TypeScript, S3–S6 in Rust only.
- OD-30 no versioning and no backward compatibility: no protocol major, aliases, capability flags, old IDs, legacy packs or migrations; the IDE is aligned once, last.
- OD-31 canonical hashes identical across the TypeScript→Rust cutover; no IDE build during Stream S.

**Open, asked of the owner on 2026-12-14** (none blocks S0): where in the suite the tuning and sound cases are and how the blind runner is reached (OD-2); what becomes of `ir.edit` and the direct `ir.rename` (S1-18); whether the proposed fallback after a stop at R2 (S3–S6 in TypeScript) stands.
