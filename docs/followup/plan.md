# sherpa follow-up: close the audit gaps, refine the engine, rewrite it in Rust, then re-align the IDE

**Status:** owner decisions recorded 2026-12-14 (§9, all 19 answered). **Amended 2026-12-14:** Wave S7, the rewrite of the engine in Rust with the same behaviour and the removal of Node, added to Stream S (§5.4), with Stream I re-aimed at the Rust binary (§6); its decisions OD-20…OD-28 are answered (§9). **Re-ordered 2026-12-14 (OD-29):** S0 → S1 → S2 → S7 (R0 … R9) → S3 → S4 → S5 → S6 → Stream I. S0–S2 and S7's pre-wave R0 are written in TypeScript; S7 ports that engine to Rust; S3–S6 are written in Rust only. **OD-30 (2026-12-14): no versioning and no backward compatibility.** The app is being created: the protocol and the file formats change as items need them; there are no deprecated aliases, no old IDs, no legacy packs, no migration of existing projects or data, and no byte-identity across the TypeScript→Rust cutover. The IDE is re-aligned once, **last**, in Stream I. **Owner:** William (mobliam). **Written against:** repository `Artides/Sherpa`, branch `develop` @ `e4fdcfd`, protocol 1.1.0, decisions up to 0172.

**Amended 2026-12-16 (owner, OD-32 and OD-33):** from S7-R4 the Rust port is compared on valid behaviour, the protocol, exit codes, rule IDs and records, not on JavaScript's error wording for malformed input, and R4–R8 may be designed as idiomatic Rust (OD-32); S3–S6 are split into a **build** part before Stream I and a **measure** part after it (OD-33). New order: **S0 → S1 → S2 → S7 (R0 … R9) → S3–S6 build → Stream I → S3–S6 measure (with S5-08) → CR-1 → Stream I-2.**

**Where this lives in the repository** (the first commit of the session puts it there, §0.3):
- this plan: `docs/followup/plan.md`;
- the three audit reports: `docs/followup/audit/correctness.md` (C-1…C-16), `docs/followup/audit/scalability-sdd.md` (S-1…S-17), `docs/followup/audit/judges-gates.md` (J-0…J-22, experiments E0–E9);
- the 11 failing tests that reproduce the correctness findings: `docs/followup/audit/correctness.test.ts` (outside `test/`, so they do not run in CI until adopted per Appendix C).

**The audit reports predate the owner's decisions.** They are kept unchanged as historical evidence. Where a report recommends something a decision has since replaced (role checks, per-element acknowledgement, several signatures per flow, a default spend cap, Windows in v1), **this plan wins**. Appendix B records the lead architect's verification of the reports against the code.

This file is both the plan and the brief for the session that executes it. **If you are that session:** read §0 to §3 before anything else, then do what §0.4 says. **Order (OD-29): S0 → S1 → S2 → S7 (R0 … R9) → S3 → S4 → S5 → S6 → Stream I.** After S2 and the TypeScript pre-wave R0, the engine is tagged `ts-oracle`, rewritten in Rust and proven equal to that tag by a differential harness (S7). The Node engine is then deleted (S7-R9), and the last Node runtime need (the packs' `.mjs` scripts) goes in S5-08. S3–S6 are built directly on the Rust engine, and Stream I re-aligns the IDE against the Rust binary once S6 closes Stream S. You start **after** the Rust IDE of `docs/ide/plan.md` has been implemented (fully or in part) in the `ide/` workspace of the same repository, on its own branch.

No model was called to write this plan and nothing was pushed. Held-out cases of the seeded suite were never read; where this plan mentions them, it gives counts only, and so must you.

### Decisions recorded 2026-12-14 (summary; details in §9)

| # | Decision | What it does to this plan |
|---|---|---|
| P-A / OD-3 / OD-7 | **One human green light** per flow, at the spec→code boundary, proposed only when the spec is high-confidence; judge findings become questions to the person during the iteration before it; after it, only program gates, and failures return to iteration | Wave S2 rewritten ("the single green light"); per-element acknowledgement, sub-signatures and the artifact cap dropped; routing of findings to people moves into S2 |
| P-B | **Everything is resumable** after any interruption (crash, kill, or request) | New cross-cutting rule §2.1-3 and item S1-00 ("kill mid-step" tests for every long step) |
| P-C / OD-6 | **No roles**: anyone with repository access may do anything; correctness is judged by git review | S1-01 rewritten (remove roles); C-1 becomes "no partial apply" (S1-02); IDE role pre-check dropped |
| P-D / OD-10 | **Signatures optional**: an approval is a recorded act bound to the packet hash, committed; identity from git; SSH signing an opt-in project option; no silent default key | S1-17 rewritten; the "real keys" blocker of the sample freeze disappears |
| P-E / OD-18 | **Independent evaluator**: the policy never approves; it becomes the measured "high-confidence" criterion, judged by a model that did not write the spec, in a clean context | New S4-11, S2-06, S5-06 rewritten; criterion LCB95 ≥ 0.85 on ≥ 120 defects + false-block bound on ≥ 30 independent sound files |
| P-F / OD-12 | **Model tiers** (top / balanced / low) per gate and role, mapped to concrete models by the developer; E7's rule fixed now | New S4-12; experiments report per tier; E7 rule in §8.4 |
| P-G / OD-15 | **Cross-platform resolution before exceptions**; `close` reverts the draft, `park` is a real resumable state | New S2-07; S1-14 decided |
| OD-1 | Experiments run on the owner's **subscription** (`claude-code`) until its limit or the task's end; no API key, no batch, no per-experiment approval; spend recorded (notional, at config prices) | §2.1-10, §8, §11 rewritten |
| OD-2 | Suite stays **outside** the repo; grow to ~150 defects (~75 tuning, ~75 held-out rotated after each confirmatory run), ≥ 30 independent sound files; held-out by a blind agent; ~10 domain cases by the owner or a named person | S5-01 |
| OD-4 | Measure on a **copy** with the approved freeze (0165) applied; defuse `Q-1` now; real freeze later (no keys needed under P-D); `--now` for tests | S0-15 first item; S3-01; new S5-08 |
| OD-5 | `flow.status` becomes a **pure read** | S1-03 |
| OD-8 | Packet text and object persisted per hash under `.sherpa/changes/<id>/packets/`, committed, with a read method | S1-12 |
| OD-9 | Indistinguishable intent → a question to the person, new round within the limit, then exception packet | S1-11 |
| OD-11 | **No default spend cap** for now; cumulative cost visible; measure costs on real app cases, then decide. **Amended 2026-12-16 (CR-1 OQ-3): no cap at all; the optional `budgets.change` is removed in S5-07** | S1-16 rewritten; new S5-07 |
| OD-13 | **macOS only** for now (engine and IDE); Windows and Linux are follow-ups | macOS CI added (S0-14); Ubuntu job kept; CRLF/paths/Windows moved to §5.9 (deferred); Stream I restates IDE v1 as macOS-only |
| OD-14 | Collision-free IDs for new records; titles always beside IDs. **Format superseded by OD-24: GUID (UUIDv7)**; old IDs not supported (OD-30) | S6-08 |
| OD-16 | The team does **not** use the IDE before Stream I is done | §6.1 rewritten (no interim patch) |
| OD-17 | **One merge at the end** of Stream S, by the owner | §0.3 |
| OD-19 | All small defaults accepted (env override only with `--allow-env`; high-risk review G2-only until E7; project profiles in G0's fingerprint; packs changed with the next sample freeze (version number only for unit keys, OD-30); `sherpa gc` 30 d / 2 GB cache, 90 d run logs; per-project e-mail allowlist) | S0-10, S0-19, S5-08, S6-04, S6-09 |
| T1 | Confirmed: brief (G1), Behavior and intent signatures and G3 approvals become recorded answers / program verdicts; **release (G5) keeps its own act**; one green light **per attempt** (a failure after it returns to iteration and needs a new green light) | S2-01, S2-05 |
| T2 | Confirmed: hand code the model would rewrite becomes a **question** that returns the flow to iteration (keep / accept regeneration / adapt), then a new green light | S2-05 |
| T3 | `Q-1` (sample only, not a tool defect): the owner's answer is the default, **"No, archived notes are not shown anywhere."** Record it as the first act possible | S0-15 |
| T4 | Confirmed: the session never gives the real sample's green light (owner does, S5-08); G0 accepts only on copies; the sample's old unsigned approvals are not counted; the port-owner sign-off for L4 ports (0080) is removed with the roles | §2, S1-01, S5-08 |
| T5 | ~~Breaking changes grouped in protocol 2.0.0; the 1.x IDE does not connect until Stream I~~ **Superseded by OD-30:** no protocol-version choreography; the protocol changes as items need; the IDE is re-aligned once in Stream I | §2.1-15, I-2 |
| T6 | Confirmed: a decision file records the owner's **standing go-ahead** for real-model runs, scope: measurement/improvement experiments only, on copies only; reaching the subscription limit pauses the work | §2.1-10 |
| T7 | Independent evaluator: **another Claude tier in a clean context** for now; an external provider is a follow-up evaluated with E10 | S4-11, §8 |
| T8 | Suite lives at `~/Projects/sherpa-blind/` on the owner's Mac (outside the repo). New cases are written by a **model of another family** from `docs/followup/suite-generation-prompt.md`, placed in `sherpa-blind/x/`, checked with `f/tools/check.ts` and split by seed without printing content; scoring of held-out is count-only by the harness (0108). Owner-written domain cases are not required | S5-01 |
| OD-20…OD-28 | **Answered 2026-12-14** (§9), as amended by OD-29: engine and IDE are two complementary tools (engine standalone, IDE depends on it; shared crates, one-way); shared `sherpa-protocol` from Stream I; `sherpa pack-tool` written **in Rust** in S5-08 with packs 0.4.0; sample embedded in the binary; **GUID (UUIDv7) IDs** (S6-08, in Rust); OD-25 moves 1, 3 and 4 approved, move 2 reshaped by OD-29 (byte order stays in R0, `pack-tool` goes to S5-08 in Rust); YAML fallback decided at R2; effort ~55–70 session-days accepted with stops R2/R5/R8/R9; byte order instead of ICU (in R0) | Wave S7 (§5.4); "S7 note" lines in S0-08, S2-01, S5-08, S6-07, S6-08, S6-10; Stream I re-aimed at the Rust binary (§6); RQ-39…RQ-48 |
| OD-29 | **Order changed (2026-12-14): S0 → S1 → S2 → S7 (R0 … R9) → S3 → S4 → S5 → S6 → Stream I.** S0, S1, S2 and R0 in TypeScript, tag `ts-oracle`; S7 R1–R9 port that engine to Rust; S3, S4, S5, S6 written only in Rust; Stream I after S6 | Reasons: the oracle carries no audit bugs, and the flow design is stable before it is ported; S3–S6 are written once. Costs: the judge experiments (E1–E10) and `pack-tool` wait for the rewrite, and Node stays as a runtime need for the pack scripts until S5-08. §0, §5.0, §5.4 moved after S2, S3–S6 restated for Rust, the Node removal split into R9 (engine) and S5-08 (pack scripts), §7, §8, §11, §12, Appendix A |
| OD-30 | **No versioning, no backward compatibility (2026-12-14):** "The app is being created and has no backward compatibility to keep. The only thing that matters is that the IDE is aligned as the LAST step, after the rewrite and after the gaps are closed." | Removes: the protocol 2.0.0 major, deprecated aliases, capability flags and version-skew handling (§2.1-15, §2.3, S0-01 dropped); old `CH-n`/`D-nnn` IDs (S6-08 re-IDs the sample and fixtures); legacy `{node}` pack refusal and re-copy advice; the operation-log epoch (OD-26); reading projects written by older engines; byte-identity across the cutover (S7's proof compares behaviour, with YAML/JSON compared as parsed data; no eemeli-compatible emitter, no Document-model port, no JS number or ICU parity); compatibility-only version bumps. Keeps: the order of OD-29 and the IDE-last rule; version numbers only where engine logic uses them (the pack version inside unit keys). S7 effort re-estimated at ≈ 47–60 session-days |
| OD-31 | **Canonical hashes identical across the cutover; no IDE builds in Stream S (2026-12-14)** | Rust's `hashOf` equals the oracle's (unit keys, lock, packet and approval hashes; N11 by value; R1/R4/R5/R9 and go/no-go 7); the sample stays valid at R9 with no model call and no re-lock (SR-19 removed). §2.2 questions 7–9 removed: the IDE-impact check records queue entries from the engine's diffs only, and Stream I does all IDE building |
| OD-32 | **The port's equivalence from S7-R4 (2026-12-16):** "keeping the same functionality", R4–R8 need not reproduce JavaScript artefacts on input nobody can reach | Strict, as before: CLI and JSON-RPC results and events (the IDE's contract), exit codes, rule IDs, every record and hash compared as data (OD-31 unchanged), stored oracles, behaviour on valid projects, the bug-for-bug ledger for valid behaviour. Allowed to differ, each recorded as a catalogued difference: the wording of errors on malformed input (JavaScript's `TypeError` texts, the order in which two errors on one broken file are found). R4–R8 may be structured as idiomatic Rust; the TypeScript tests stay the spec. R1–R3 keep the strict proof they already have |
| OD-33 | **S3–S6 split around Stream I (2026-12-16):** the items that change what the IDE sees are built (scripted tests only) before Stream I; the measurement items and every real-model run come after it | Build: S3-05, S4-01…S4-09 (S4-07's and S4-01/S4-02's prompts with scripted tests), S4-11, S4-12, S5-04, S5-05, S5-07 (the `budgets` removal), S6-01, S6-02, S6-04, S6-05, S6-07, S6-08, S6-09, S6-10. Measure: S3-01, S3-02, S4-10, S5-01, S5-02, S5-03, S5-06, S5-07 (the cost runs), S6-03, S6-06, S5-08, and one batched set of real-model runs (the G0 re-accepts of every changed prompt, S4-08's stability canary, the full crash-recovery harness). Until the measure part the changed prompts are not accepted for real use |
| T9 | **The user never edits the IR** (14 December): an IR change is only the result of one of the two flows. The IDE shows the IR read-only and hides the element edit (IDE plan 0.4 point 9). Engine side to decide in Stream S: remove or restrict `ir.edit` and flow A's direct-edit entry (`ir.bump` + `ir.edit` → `flow.start {ir}`). Rename and quick-fixes become spec flows (owner, 14 December): the preview stays, the act starts a spec flow, and the engine applies the refactoring deterministically inside it (no model), then gates and the single green light | S1-18 |

---

## 0. How to start

### 0.1 Role

You are a senior software architect and TypeScript/Rust engineer. You work on **sherpa**, the headless engine (`src/`, TypeScript, CLI plus `sherpa serve` JSON-RPC), and then on **sherpa IDE** (`ide/`, Rust), which is only a client of the engine. Your job, in this order (OD-29): (1) **Stream S**: close the gaps the audits found in the engine and bring it to the owner's principles P-A…P-G (§2.1), wave by wave: S0, S1 and S2 in TypeScript; then Wave S7, which **rewrites the engine in Rust with exactly the same behaviour and removes the Node engine**; then S3, S4, S5 and S6 directly in Rust; (2) **Stream I**: once Stream S is closed, align the IDE with every engine change and fix the IDE's own flaws. The name is always written lowercase: sherpa.

### 0.2 Preconditions (check them; report each as true/false before any code)

1. The IDE exists (I0–I9, and I10 "Design alignment" of `docs/ide/design-alignment.md` with its report `docs/ide/reports/I10.md`). `ide/` holds a Cargo workspace; `docs/ide/plan.md`, `docs/ide/followups.md`, `docs/ide/decisions/` and `docs/ide/reports/` exist. Find the IDE branch (the IDE plan names it `ide/main`), note its head commit, and whether the owner merged it into `develop`.
2. Read, in this order: `CLAUDE.md`; this file in full; the three reports in `docs/followup/audit/` (remember they predate the decisions); `docs/ide/plan.md`; `docs/ide/followups.md` (every `F-nn`); the IDE milestone reports in `docs/ide/reports/`; the **actual code** under `ide/` (at least `sherpa-protocol`, `sherpa-client`, `ide-core`: the flow driver, the refresh logic, the signing view-model, the snapshot logic of the editor, the `FakeEngine`); `docs/ide-guide.md`; `docs/protocol.md`; `docs/followups.md`; `docs/sherpa.md` §5, §6, §9, §11 and Appendix A (Italian; where it and `src/` differ, `src/` is right).
3. Build a table **"IDE milestones and guards"**: for each IDE milestone I0–I10, done / partial / not started (from its report and the code); and for each IDE guard listed in Appendix A (column "IDE today / Stream I"), whether the IDE implements it, where (file:line), and with which test. This table drives Stream I.
4. `git status` is clean on `develop`, and `develop` is up to date with its remote (`git fetch` then compare; do **not** pull into a dirty tree).
5. Toolchains (macOS is the reference platform, OD-13): Node ≥ 22 and `npm install` succeed; `npm run typecheck && npm test` passes on `develop` as it is (note any test that only times out on a slow machine, as the audits saw with two tests of `test/change.test.ts`); `ssh-keygen -Y` works (the current signing tests need it until S1-17 makes signing optional); the Rust toolchain of the IDE's pin (`ide/rust-toolchain.toml`) is installed; it is the one Wave S7 and S3–S6 use for the engine. The IDE itself is not built during Stream S (OD-31), with `cargo-nextest` and `cargo-deny` installable. Node is needed for S0–S2, R0 and the S7 oracle until S7-R9. After that it is needed only to run the packs' `.mjs` scripts on real tools, until S5-08 (OD-29). Record versions.
6. **The date, and the sample's parking.** The sample's brief question `Q-1` **parks every IR of `examples/notes` from 2026-12-24** under the real clock (verified, Appendix B, N-1). Engine tests use a fixed `NOW` and are not affected; a real-clock `sherpa serve` on a copy of the sample (the IDE's live tests, demos, the experiments of §8 if run on the real clock) is. Check today's date, whether the owner has already answered or reopened `Q-1`, and whether this has bitten the IDE's tests. S0-15 is the first item you implement.
7. Highest decision number: `ls docs/decisions | sort | tail -1`. It was `0172` when this plan was written. Your decisions take the next free numbers. The first one you write records the owner's answers of §9 (one file per principle P-A…P-G, or one file for all, citing §9).
8. **The seeded suite** (outside the repository, OD-2): ask the owner where the tuning + sound part is and how the blind runner for held-out cases is reached. You never receive held-out content.

### 0.3 Git rules

- Cut **`sherpa/followup`** from up-to-date `develop` for Stream S. All of Stream S lives on it.
- **One merge, at the end (OD-17).** The owner merges `sherpa/followup` into `develop` once, after the Stream S final report. You never push, never merge into `develop` or `main`, never commit to `develop` or `main`, never force-push, never rewrite published history. Rebase `sherpa/followup` on `develop` only if the owner asks.
- **Stream I branch `ide/followup`.** Preferred: wait for the owner's merge of `sherpa/followup` into `develop`; then cut `ide/followup` from the IDE branch and merge `develop` into it locally (or cut it from `develop` if the owner has already merged the IDE there). If the owner asks you to start Stream I before that merge: cut `ide/followup` from `sherpa/followup` and merge the IDE branch into it locally. Either way, the result is never pushed or merged by you.
- One commit per coherent step (one work item, or one part of it), with the work item ID in the subject, e.g. `S1-02 (C-1): apply the green light in staging, then swap`. Cite decision numbers as the repository does ("0173: …").
- **Order on the branches (OD-29).**
  - S0, S1, S2 and S7's TypeScript pre-wave R0 are committed on `sherpa/followup`. At the end of R0, tag its head **`ts-oracle`** (a local tag).
  - Cut **`sherpa/rust`** from that tag; every S7 slice (H, R1…R9) commits there, with the slice ID in the subject (e.g. `S7-R2-03: CEL facade strictness`). The TypeScript engine changes after the tag only under the bug-for-bug rule (S7-H; a new tag `ts-oracle-2` by decision).
  - At the cutover (S7-R9), tag the last commit with the Node engine **`ts-final`** (local), delete the Node engine, and merge `sherpa/rust` into `sherpa/followup` locally.
  - **S3, S4, S5 and S6 are then committed on `sherpa/followup`, in Rust only**; no TypeScript engine exists any more.
  - Tags and branches are never pushed. The owner's single merge (OD-17) is unchanged and comes after S6, the last wave of Stream S.
  - `ts-final` is a reference point only (OD-30): nothing promises that it reads what the Rust engine writes.
- Commit with the git identity configured on the machine that runs this session (the person who runs it is the author), unless the owner says otherwise. Under P-D that identity is also what the engine records as the author of acts you perform.
- **First commit on `sherpa/followup`:** this file as `docs/followup/plan.md`, the three reports under `docs/followup/audit/`, and the audit tests as `docs/followup/audit/correctness.test.ts`, all unchanged. Adopting the tests into `test/` is S0-02. Later edits of this plan (status marks, the re-alignment queue of §12) are committed with the work they record.

### 0.4 Before you write code: what to answer

Reply to the owner with the following, then start Wave S0 unless the owner has asked you to wait (no open decision blocks S0):

1. The precondition results of §0.2 (true/false, with evidence), and the "IDE milestones and guards" table.
2. Anything in this plan that the code now contradicts. Run `git log e4fdcfd..develop -- src schemas prompts packs` and re-check every finding whose file changed. Re-run the audit tests (Appendix C): a test that now passes means someone else fixed its finding; check and mark the item done-by-others.
3. Any owner decision recorded after 2026-12-14 (in `docs/decisions/` or this file) that changes §9.
4. Your assumptions, and the order you will take within Wave S0 (S0-15 first). The order of the waves is fixed by OD-29: S0 → S1 → S2 → S7 (R0 … R9) → S3 → S4 → S5 → S6 → Stream I.
5. **The Rust rewrite (Wave S7, §5.4) and the order (OD-29).** OD-20…OD-29 were answered on 2026-12-14 (§9). Apply them as follows:
   - OD-25 move 1: S0-08 is deferred into S7-R8, and S6-07's cache is decided by measurement in Rust.
   - OD-25 move 3 and OD-30: deprecated aliases are simply deleted in S2 (and no new ones are ever kept); dead code goes with them.
   - OD-25 move 4: the real engine version is written in Rust in S6-10.
   - OD-28: byte order instead of `localeCompare` stays in R0, in TypeScript before the tag (OD-29).
   - OD-22: `sherpa pack-tool` is written **in Rust** in S5-08 (OD-29); the packs and the sample's pack copies are simply changed, with no legacy handling (OD-30).
   - OD-24: GUID IDs (UUIDv7) are written in Rust in S6-08; old `CH-n`/`D-nnn` IDs are not supported (OD-30).
   - OD-26: dropped by OD-30 (old operation logs are dropped or regenerated; no epoch).
   - OD-30: no versioning, no backward compatibility, no migration; S7 proves equal behaviour, not equal bytes; the IDE is aligned last.

   Ask only about anything this file still marks as open.

### 0.5 Reports and stops

At the end of every wave (S0, S1, S2, S7 slices `S7-R0`, `S7-H`, `S7-R1`…`S7-R9`, then S3…S6) and every Stream I phase, write `docs/followup/reports/<wave>.md`. **Stop for the owner** at these points:
- at the end of S1;
- at the end of S2: the green-light redesign changes the whole flow, and this stop is also the go-ahead for R0 and S7;
- after S7-R2 (go/no-go on CEL semantics and the interpreter's vectors and walks as data; if the rewrite stops, S3–S6 resume in TypeScript from `ts-oracle`: proposed default, owner may change);
- after S7-R5 (every no-model command at parity);
- after S7-R8 (go/no-go to delete the Node engine);
- after S7-R9 (Node engine gone; go-ahead for S3 on the Rust engine);
- at the end of S6 (= the Stream S final report);
- at the end of Stream I;
- whenever the subscription limit of OD-1 is reached. Other waves continue after their report. Each report has these sections, in this order:

1. **Done:** each work item, with its commit(s).
2. **Checks:** each acceptance criterion with the command run and what it showed (verified by running); separately, what you believe but did not run.
3. **Audit tests:** which of the 11 turned green (and were flipped from `it.fails` to `it`), which remain. In S7 reports: **Differential and parity ledger** instead (corpora and cases run, diffs found and fixed, normalisation rules used, BUG entries, ported / differential / waived per file). In S3–S6 reports: confirm that the 11 audit tests, now Rust tests (`tests/audit/correctness.rs`), are still green.
4. **Resumability:** the kill-mid-step tests added for this wave's long steps (P-B), and their results.
5. **IDE impact:** the IDE impact check of §2.2 for each change, the regenerated `docs/protocol.md` diff in one paragraph, and every entry added to the re-alignment queue (§12).
6. **Spend:** model use on the subscription (OD-1), notional dollars at config prices, per experiment and run ID; whether the subscription limit was hit.
7. **Decisions recorded:** new `docs/decisions/NNNN-*.md`.
8. **Open:** what failed, new findings (IDs `N-nn`, continuing Appendix B), questions for the owner.
9. **Docs:** what changed in `docs/sherpa.md` (Italian), `docs/ide-guide.md`, `README.md`.

---

## 1. Goal, scope, non-goals

### 1.1 Goal

When this plan is done:

1. **One human green light per flow, and it means something.** A person iterates with sherpa until the spec of the change is high-confidence (every finding a judge could not settle has become a question and been answered); sherpa then proposes the green light, measured by an independent evaluator; the person gives it once; after it, only programs decide, and a failing program sends the flow back to iteration (P-A, P-E).
2. **No person's work is lost silently.** An in-place hand edit is held until its flow ends; no flow reverts files it does not own; every packet says truthfully what happens to each file; before a code flow becomes an exception, sherpa proposes a cross-platform form of the edit (P-G).
3. **Nothing half-applies, and everything resumes.** The work after the green light is applied in staging and swapped in, or not at all; every long operation, with or without a person in the loop, resumes after a crash, a kill or a request (P-B).
4. **Reads do not write; writes do not race.** `flow.status` and every `reads: true` method are side-effect free; writes are serialized across processes; files are written atomically.
5. **No roles, optional signatures** (P-C, P-D): anyone with repository access may act; an approval is a recorded act bound to a packet hash, committed, with the author from git; SSH signing is an opt-in project option.
6. **The judge chain is measured honestly** on a grown suite, with stored findings, pre-registered rules, per-tier results (P-F), and a confirmatory run whose criterion is a lower confidence bound.
7. **It scales to an app of ~50 features** without quadratic reads, blocked servers, or unbounded fan-out.
8. **The engine is one native Rust binary with the same behaviour, and Node is gone** (Wave S7, then S5-08):
   - it is proven to have the same **functionality** as the TypeScript engine at `ts-oracle` (after S2 and R0) by a differential harness that compares behaviour (outputs as parsed data, not formatting) and a complete test-parity ledger;
   - S7-R9 removes the Node engine: no `package.json`, no `src/*.ts`, no Node engine jobs in CI, no npm in the docs;
   - S5-08 removes the last Node runtime need: the packs run no Node script;
   - S3–S6 exist only in Rust.
9. **The IDE matches the engine on macOS**: every engine change adopted, every obsolete workaround removed, the IDE's own flaws fixed; it finds or carries the Rust `sherpa` binary and needs no Node.

### 1.2 In scope

- Engine: `src/`, `schemas/`, `prompts/`, `packs/`, `evals/`, `scripts/`, `test/`, `docs/` (except `docs/ide/` in Stream S), `.github/workflows/ci.yml`.
- Wave S7 (engine, after S2, OD-29): the root Cargo workspace (`Cargo.toml`, `crates/`, `xtask/`, `rust-toolchain.toml`, `deny.toml`), the differential harness, and step (a) of the cleanup inventory of §5.4 (deleting the TypeScript engine, its tests, scripts and Node tooling). Step (b), the pack scripts, belongs to S5-08. S3–S6 change the Rust crates, the `xtask` harnesses, `schemas/`, `prompts/`, `packs/` and `evals/`. The IDE workspace `ide/` is **not** touched in Stream S.
- IDE (Stream I only): `ide/`, `docs/ide/` (including restating v1 as macOS-only), the IDE's CI workflow.
- Model experiments E1–E10 on the owner's subscription (OD-1), within §8's rules.
- **Platform:** macOS is the supported platform for engine and IDE (OD-13). The existing Ubuntu CI job stays as a cheap portability signal (a suggestion of the lead pass, accepted as-is: it costs nothing to keep and catches POSIX regressions early).

### 1.3 Not in scope

- Windows and Linux support beyond the existing Ubuntu job: deferred (§5.9).
- Re-deciding owner decisions (0160, 0165, §9) unless new evidence makes you bring one back as a question.
- Spend caps by default (OD-11): only visibility now; caps are decided after S5-07 measures real costs.
- Hardware-backed keys (Secure Enclave): optional under P-D, deferred (§5.9).
- The real freeze of `examples/notes` before S5-08.
- Any behaviour change during S7: the rewrite reproduces the oracle bug for bug; fixes come after the cutover (S7-H), as ordinary items of S3–S6 or later. From R4, error wording on malformed input is exempt (OD-32).
- Writing any S3–S6 item in TypeScript (OD-29).
- **Compatibility of any kind (OD-30):** protocol versions and deprecated aliases, capability flags, old record IDs, legacy packs, reading or migrating projects and data written by older engines, byte-identical files across the TypeScript→Rust cutover. A Rust-only engine for Windows/Linux stays deferred (§5.9).

---

## 2. Standing rules

These hold for every work item of both streams. Each is checked in the wave report.

### 2.1 The rules

1. **The owner's rule on the IDE (mandatory).** *Any change made to the CLI tool sherpa may impact the IDE. At the end of every change or addition to sherpa, always verify that the IDE stays consistent, or schedule a re-alignment/implementation.* It is made operational by the **IDE impact check** of §2.2, run at the end of every Stream S work item, recorded in the commit message body (one line: `IDE impact: none | queued RQ-nn | fixed in this change`) and in the wave report.
2. **P-A: one human green light.** In every flow there is exactly **one** human approval: the green light to write native code, at the spec→code boundary, after the IRs of the change are defined and before generation. Before it, sherpa iterates with the person (human in the loop) on anything that leaves the scope of the change, bug fix or spec change unclear, until the spec is high-confidence; only then does sherpa propose the green light. Judge findings that today end as advisory notes or counts become **questions** to the person during this iteration. After the green light, generation, G3 and G4 are program gates with **no further human signature**; if one fails, the flow returns to iteration with the person (with the failure as a question), never to a second signature. The green-light packet shows briefly what was clarified during iteration and where each choice came from. Person acts before the green light (answers, intents, confirmations of a brief or of scenarios) are recorded answers, not approvals.
3. **P-B: everything is resumable.** Any operation, with a person in the loop (an interview) or fully AI-driven (a writer, a judge sweep, generation, an experiment), resumes at any moment after an interruption, whether abrupt (crash, kill) or requested by the person, without losing finished work, duplicating it, or leaving half-written files. Every long step has a **kill-mid-step test** (S1-00). Atomic writes and the process lock (S1-04), persisted packets (S1-12), the transactional apply (S1-02) and the run log serve this rule.
4. **P-C: no roles.** Anyone with access to the repository can perform any operation, as in ordinary development in an IDE; whether a change is right is judged by the people who administer source control (git review). The target design has no `owner`, `platform-expert` or `port-owner` roles and no role checks (S1-01). `waiting.who` says only "person" or "machine".
5. **P-D: signatures optional.** An approval (the green light, a decision on an exception, a dismissed question) is a **recorded act** bound to the hash of the packet the person was shown, stored in the change record and committed; the author is the git identity (optionally signed commits). SSH signing (`ssh-keygen -Y`) is an **opt-in project option**; when on, a signing act needs an explicit key or the person's settings key, never a silent default. Limit, stated plainly: nothing technically stops an agent on the person's machine from recording a green light; the defence is git review (consistent with P-C).
6. **P-E: an independent evaluator decides "high-confidence".** The policy never approves. It becomes the measured criterion that decides when sherpa proposes the green light. The evaluation is done by a model-agnostic, unbiased evaluator: a model that did not write or refine the spec, in a clean context, without the iteration history; it sees only the brief, the IRs and the programs' evidence; where possible a different model (another tier or provider) from the writer. Criterion: LCB95 ≥ 0.85 on ≥ 120 defects plus a false-block bound on ≥ 30 independent sound files (E9); until met, sherpa proposes the green light conservatively (it asks the person more).
7. **P-F: model tiers.** Gates and roles declare a tier (top / balanced / low); the developer maps tiers to concrete models per gate, including other providers; experiments report results per tier and per model (S4-12, §8).
8. **P-G: cross-platform resolution before exceptions.** Before a code flow becomes an exception, sherpa returns to iterating with the person and proposes an implementation that agrees across all output platforms and can be expressed in the IR (e.g. a hand-added iOS haptic on save becomes the IR behaviour "tactile feedback on save", mapped to `UIImpactFeedbackGenerator` on iOS and `HapticFeedbackConstants` on Android; if the IR or pack vocabulary lacks it, sherpa proposes a pack/schema extension, which goes through G0). An exception only as a last resort: the person refuses, or the behaviour is truly platform-specific (S2-07).
9. **Tests never call a real model.** Use `ScriptedProvider`, `test/support/stand-in.ts`, recorded answers (`SHERPA_RECORDING`) and the stand-in Xcode/Gradle tools. No test needs a real key (signing tests use throwaway keys, and from S1-17 most tests need none). From S3 on (Rust, OD-29) the same rule holds with the Rust equivalents: the scripted provider of `sherpa-model`, `sherpa-test-support` (the port of `test/support/`), recordings, `SHERPA_TOOLS` and the `Exec` stand-in, and a fake `claude` on `PATH`. Tests are run by `cargo nextest`, with `insta` for texts and `proptest` for properties.
10. **Model use for experiments (OD-1).** Experiments that measure or improve sherpa (§8, G0 re-accepts they need, suite writing) run on the owner's subscription through the `claude-code` provider, without per-experiment approval, until the subscription limit is reached or the task ends. No API key, no batch. Record every run's notional cost (config prices), run ID and purpose in the wave report. Anything else that calls a real model (a demo, a canary on a schedule, a run on the real sample in the repository) still needs the owner's go-ahead. Never use `claude -p` yourself outside the engine's providers.
11. **Decisions are files.** Each architectural decision is `docs/decisions/NNNN-<slug>.md` (context, decision, alternatives refused and why), next free number. Cite decision numbers in code comments and commits.
12. **Generated documents are regenerated by their scripts, never edited by hand:** `npx tsx scripts/protocol.ts` for `docs/protocol.md` (`test/protocol.test.ts`), `npx tsx scripts/schema-reference.ts` for `docs/ir-reference.md` (`test/docs.test.ts`). From S7-R8 the generators are `cargo xtask protocol` and `cargo xtask ir-reference` (`--check` in CI), which must first reproduce both files byte for byte; after S7-R9, and so for all of S3–S6, they are the only ones.
13. **`docs/sherpa.md` stays truthful, in Italian.** Every behaviour change updates the section that describes it, and Appendix A when a listed divergence is closed. `README.md` and `docs/ide-guide.md` (English) follow the same rule. P-A…P-G change the description of the flows (§1.3–§1.5, §2.8, §6): rewrite those sections as the items land, not at the end.
14. **The sample is not touched casually.** `examples/notes` stays frozen with its generated code until S5-08; CI's `drift`, `ir replay` and the clean-clone replay stay green. A change that would alter the sample's committed bytes is called out in the wave report with its replay result. Experiments run on copies (OD-4).
15. **The protocol changes as the items need (OD-30).** No version bookkeeping and no compatibility: methods, fields and acts are added, reshaped or removed as each item needs; no deprecated alias is kept; no version-skew handling. The `protocol` field of `rpc.hello` stays a plain number that changes when the wire changes. `rpc.describe` and the generated `docs/protocol.md` stay, because they are useful. The IDE does not follow the engine during Stream S (OD-16); it is re-aligned **once, last**, in Stream I, to the protocol as it is at S6 exit (§12 lists every change).
16. **Fixes are test-driven.** A finding with an audit test is fixed only when that test turns green and is flipped from `it.fails` to `it` in the same commit (tests whose premise a decision removed are rewritten first: Appendix C). A finding without one gets a new failing test first. All 11 audit tests are green at the end of S1, before the port. In S3–S6 a new failing Rust test comes first; it is committed with its fix, or committed earlier with `#[ignore = "fixed by Sx-nn"]` and un-ignored in the fixing commit.
17. **Say what is checked and what is assumed.**
18. **Language:** code, comments, docs, commits in English; `docs/sherpa.md` in Italian.
19. **Held-out cases are count-only.** Never read, quote, list by ID or classify a held-out case. Report held-out results as counts and intervals only.

### 2.2 The IDE impact check (run at the end of every Stream S work item)

Answer each question in the commit body or the wave report, **from the engine's own diffs only** (protocol, `rpc.describe`, docs, behaviour). **No IDE is built or run during Stream S (OD-31):** no scratch merges, no IDE tests, no budget runs. The output of the check is the queue entry (what changed, why the IDE must follow, which IDE crate or screen, acceptance); Stream I does all IDE building and validation. If any answer is "yes", append an entry to the re-alignment queue (§12) — the IDE is not changed during Stream S (OD-16: nobody uses it meanwhile; Stream I drains the queue). **This applies to every S7 slice** (R0 items, H, R1…R9), and to every S3–S6 item, which is written in Rust and queues its RQ entries exactly as before: the wire must not change in S7, so the expected answers to 1–3 are "no"; a "yes" there is a parity defect to fix, not a queue entry. What S7 changes for the IDE (no Node, the binary, start-up, version, testkit, CI, protocol crate) is queued as RQ-39…RQ-48.

| # | Question | How to check |
|---|---|---|
| 1 | Did `docs/protocol.md` change? | S0–S2 and R0: `npx tsx scripts/protocol.ts && git diff --stat docs/protocol.md`; S7 from R8: `cargo xtask protocol` too (both must agree); S3–S6: `cargo xtask protocol && git diff --stat docs/protocol.md`. Paste the method/field-level summary |
| 2 | Did any RPC method, parameter, result field, flag (`reads`, `long`, `signs`, `base`), event, error code or `data.exit` change, appear or disappear? | S0–S2: the diff of the `rpc.ts` table and of `EVENT_TYPES`, and `rpc.describe` before/after (a tsx one-liner calling `describe()`). In S7: `sherpa serve` of each engine, byte-identical except `engine.version`. S3–S6: the diff of the `sherpa-protocol` method table, events and errors, and `rpc.describe` before/after |
| 3 | Did the `rpc.hello` result change? | the hello result (`rpc.ts` in TypeScript; `sherpa-server` in Rust) |
| 4 | Did a behaviour the IDE relies on change, even with the same wire shape? (step order in `flow.status`, `waiting` contents, when a packet hash changes, what a refusal says, what is held or reverted on disk, which person acts exist) | read the IDE's `ide-core` flow driver and view-models against the change |
| 5 | Does `docs/ide-guide.md` still describe the engine? | update it in the same change if not |
| 6 | Which IDE guard or workaround becomes obsolete or wrong? | Appendix A column "IDE today / Stream I", and `docs/ide/followups.md` entries whose "Re-alignment" note names this behaviour |

**Queue entry format** (append to §12, number `RQ-nn` in order):

```
### RQ-nn: <title>
- Engine change: <work item ID and commit>
- What changed: <method/field/behaviour, before → after>
- Why the IDE must follow: <what breaks, or which guard is now obsolete or wrong>
- IDE crate / screen: <e.g. ide-core flow driver; packet drawer (7.4); sherpa-protocol snapshot>
- IDE follow-up it closes or touches: <F-nn of docs/ide/followups.md, or none>
- Acceptance: <the IDE test or call-log assertion that proves the re-alignment>
- Behaviour name: <the name of the behaviour, if any (§2.3: a name only, OD-30)>
```

### 2.3 Capability flags (dropped by OD-30)

The earlier design added `capabilities.fixes` to `rpc.hello` so a re-aligned IDE could assert which engine fixes exist (S0-01). OD-30 drops it: the IDE is aligned once, at the end, to one engine, so there is no version skew to guard against. The quoted strings in items and in §12's "Capability" column (`"status-pure"`, `"green-light"`, …) remain as **names for behaviours** used in the queue and the reports. Nothing sends or asserts them.

---

## 3. Context in one page

- **Today (`e4fdcfd`): two flows over one record** (`.sherpa/changes/CH-n.yaml`): A (spec → code) and B (code → spec → code). `flow.status` decides the step; `waiting` names the person act. A person signs the brief (G1), Behavior per round, the intent, and one **Result** that freezes the drafts, regenerates both targets and records every G2/G3 approval (0170, 0171). Roles (`owner`, `platform-expert:<t>`, `port-owner:<p>`) decide who may sign what; approvals are SSH-signed.
- **Target (the owner's decisions):** the same two flows and record, but **one** recorded human act per flow, the green light at the spec→code boundary (P-A), preceded by iteration in which every unsettled judge finding is a question; no roles (P-C); optional signatures (P-D); an independent evaluator decides when to propose the green light (P-E); everything resumable (P-B).
- **Gates** G0–G5 are programs with layers that stop at the first failure; judges (verifier, probe, high-risk reviewer) advise or block by rules in `src/core/gates/findings.ts` and `g2.ts`.
- **What the audits found, in one line each:** the Result is signed before its roles are checked and can half-apply (C-1); in-place hand edits are not held (C-2, C-6); `flow.status` writes during writes (C-4); the facade dead-ends (C-3, C-5, C-9, C-7, C-8); one signature covers an unbounded, count-only fan-out (C-10, S-5, J-13, J-14); "seen but not blocked" is advisory by construction (J-1); no blocking judge compares behaviour with intent (J-2…J-9); the suite is too small for the decisions made on it (J-12); reads are O(n²) and block the server (S-1, S-2); CRLF/Windows and env leaks break determinism (S-9, S-10).
- **Order (OD-29, amended by OD-33): S0 → S1 → S2 → S7 → S3–S6 build → Stream I → S3–S6 measure.** After S2 and R0, the engine is rewritten in Rust with the same behaviour, proven by a differential harness against the TypeScript engine tagged `ts-oracle`, and the Node engine is removed (S7). S3–S6 are built in Rust, and the pack scripts lose Node in S5-08. Stream I then aligns the IDE with the native binary (§5.4, §6).
- **What was verified for this plan:** all 11 audit tests were re-run on 2026-12-14 against `e4fdcfd` with the scripted provider: **11 failed of 11**, each on the behaviour the engine should have (229 s). Every High/Critical finding labelled READ or INFERRED was spot-checked at its file:line (Appendix B).

---

## 4. Findings, merged

Severity is the highest any audit gave, corrected by the verification pass (Appendix B). Confidence: **TEST** reproduced by a failing audit test (re-run 2026-12-14); **MEASURED** timed or computed on a copy; **READ** verified at file:line by the lead pass; **INFERRED** follows from the code, not observed. "Decision" names the owner decision that reshaped the fix. The full old-ID → work-item map is Appendix A.

| Merged finding | Old IDs | Sev. | Conf. | Decision | Work items |
|---|---|---|---|---|---|
| Result signed before roles are checked; partial apply | C-1, S-6, C-16 (answerProblem) | High | TEST | P-C: no roles; P-A, P-B: no partial apply | S1-01, S1-02 |
| `flow.status` (a read) writes; no process lock; non-atomic writes; stale-record writes | C-4, S-3, C-16 | High | TEST | OD-5 pure read | S1-03, S1-04 |
| In-place flow B edit not held; target-wide reverts; `diff.patch` never compared | C-2 | High | TEST | — | S1-05 |
| Exception `freeze` with no draft: "absorbed" is a lie, edit reverted | C-6 | High | TEST | P-G | S1-06, S2-07 |
| Stale staged packet deadlocks the facade; fate fixed at `flow.next` | C-5 | High | TEST | P-A (fewer packets) | S1-07 |
| Rebase after an applied Result dead-ends; frozen G2 approvals voided | C-3 | High | TEST | — | S1-08 |
| A flow at `ready`/`neutral` does not hold its IR | C-7 | Med-High | TEST | — | S1-09 |
| Worktree base taken from the working tree; CH-n reused | C-8 | Medium | TEST | OD-14 | S1-10, S6-08 |
| Intent flow with no kept scenario stalls (`waiting: null`) | C-9, sherpa.md App. A suspect 1 | Medium | TEST | OD-9 | S1-11 |
| Packet text never persisted; gate inputs in gitignored logs | C-11, S-11 | Medium | READ | OD-8 | S1-12, S5-05 |
| Token Result overwrites the whole token file | C-12 | Medium | READ | — | S1-13 |
| Exception close/park leaves an orphan draft; `park` = `close` | C-14, App. A #25 | Medium | READ | OD-15 | S1-14 |
| Person's bytes survive a failed absorbing Result only in a per-machine cache | C-15 | Medium | INFERRED | P-B | S1-02, S1-00 |
| No default change budget; per-run caps reset; caps not checked on most steps | C-13, S-14, App. A #7 | Medium | READ | OD-11: no default cap; visibility; measure first | S1-16, S5-07 |
| Silent default signing key; no separation of duties | S-8 | Medium | READ | P-D, P-C | S1-17 |
| `unifiedDiff` refused by `git apply` near EOF; exit-4 re-run of `write`/`interview` unverified | C-16 | Low | MEASURED / INFERRED | P-B | S0-12, S1-00 |
| One signature over an unbounded, count-only fan-out; G3 not bound to the staged packet; approvals not linked to the decision; 11 Dec per-element acknowledgement not implemented | C-10, S-5, J-13, J-14, J-15 | High | READ | **P-A replaces the design**: one green light after high-confidence iteration; programs after it | S2-01…S2-06 |
| Verify labels guesses "verified"; advisory findings cannot be acted on | J-19, J-13 | Low / High | READ | P-A: findings become questions | S0-11, S2-02 |
| Seen-but-not-blocked is advisory by construction | J-1, S-7 (part) | High | READ + MEASURED | OD-7 via P-A: route to the person | S0-04, S2-02, S3-02 |
| Coverage cannot block and is filed against the file ID | J-2, S-7 (part) | High | READ | P-A | S2-03 |
| Trace reads prose of ~22% of elements; probe has no brief; compositions unjudged; passes need no evidence | J-3, J-4, J-6, J-8, J-9, S-7 | High | READ + MEASURED | P-E | S4-01…S4-06, S4-11, S5-04 |
| Reviewer's only G0 case is caught by the linker; reviewer lacks brief and probe-reading | J-5, J-11, J-18 | High | MEASURED | OD-12 rule fixed | S0-06, S4-07, E7 |
| Per-case judge output deleted | J-0, J-7 | Medium | READ | — | S0-03 |
| Suite too small; sound files ≈ 4 independent; 25/15 check weak | J-12 | High | MEASURED | OD-2, P-E | S5-01, S5-02 |
| Verdict cache per machine re-samples on a new machine; other stochastic layers unmeasured | J-16, J-17 | High / Medium | READ | — | S3-05, S4-08 |
| Effort capped at `high`; no samples/aggregate; `maxTokens` too low; no tiers | J-10, J-22 | Medium | READ | P-F | S0-05, S4-12 |
| Harness skips layered order and `mergeFindings`; `elementHashOf` by last ID segment | J-20, J-21 | Low | READ | — | S0-03, S0-11 |
| O(n²) `status`/`workspace.state`/cost check | S-1 | High | MEASURED | — | S0-07 |
| Synchronous reads block the server | S-2 | High | MEASURED | — | S0-08 |
| Fan-out: coverage F×R, sequential calls, whole-file cache keys | S-4 | High (time) | READ + INFERRED | — | S6-01, S6-02 |
| `status`/`workspace.state` show approvals the gates do not count | S-12 | Medium | MEASURED | P-D changes what "verified" means | S0-09 |
| Env var leaks into project-scope settings and unit keys | S-9 | Medium | MEASURED | OD-19: `--allow-env` | S0-10 |
| CRLF drift, POSIX-only paths, `sh -c`, Ubuntu-only CI | S-10 | High for Windows; deferred | MEASURED | OD-13: macOS only | S0-14 (macOS CI), DF-1, DF-2 |
| `.sherpa/` grows without bound | S-13 | Medium | MEASURED | OD-19 gc defaults | S6-04 |
| No backpressure, no event sequence, no events for `generated/`/`native/` | S-15 | Low-Med | READ | — | S6-05 |
| Agent loop resends the full transcript | S-16 | Low-Med | INFERRED | OD-1 (no API key) | S6-06 |
| Deterministic layers recomputed from scratch | S-17 | Low-Med | MEASURED | — | S6-07 |
| Sequential CH-n / D-nnn collide across branches | S-3 (part), C-8 (part) | Medium | READ | OD-14 ULID | S6-08 |
| Redaction refuses any e-mail address | S (redaction) | Low | READ | OD-19 allowlist | S6-09 |
| **New N-1:** the sample parks from 2026-12-24 under the real clock; no clock override | N-1 | High (tests, demos, experiments) | MEASURED | OD-4 | S0-15 |
| **New N-2:** `policy.show` is a read in the write queue | App. A #30 | Low | READ | — | S0-16 |
| **New N-3:** the seeded suite is not in the repository | N-3 | High (for §8) | READ | OD-2: stays outside | §0.2-8, S5-01 |
| **New N-4:** two numeric `nextId`; `listChanges` accepts only `CH-<digits>` | N-4 | Low | READ | OD-14 | S6-08 |
| **New N-5:** any schema change blocks every role until a G0 re-accept | N-5 | Medium (sequencing) | READ | OD-1 (subscription) | §8.2 |
| **New N-6:** the Markdown view drops error field descriptions | N-6 | Medium | READ (docs) | OD-4 | S4-09 |
| **New N-7:** the IDE plan's rules encode C-4, C-5, S-2, C-1, and its v1 targets three platforms | N-7 | High (IDE) | READ | OD-13, OD-16 | I-1, I-3 |

---

## 5. Stream S: the engine

### 5.0 Waves and how each item is written

**Order (owner decision OD-29, 2026-12-14; amended by OD-33, 2026-12-16): S0 → S1 → S2 → S7 (R0 … R9) → S3–S6 build → Stream I → S3–S6 measure (§5.4a).** Wave IDs are unchanged; the sections below are in execution order.
- S0, S1 and S2 are written in **TypeScript**, so that the oracle of the port carries no audit bugs and the flow design (one green light) is stable before it is ported.
- S7 starts with the TypeScript pre-wave R0 and the tag `ts-oracle`, ports that engine to Rust (R1–R8), and deletes the Node engine (R9).
- S3, S4, S5 and S6 are written **only in Rust**, on the new engine.
- Stream I starts after S6, which closes Stream S.

Waves are strictly ordered in that sequence: a wave starts when the one before it has its report (and the owner's go-ahead where §0.5 says stop). Within a wave, items are in a suggested order; an item may start early if its dependencies are done. All owner decisions are answered (§9), so no wave waits for one.

| Order | Wave | Language | Theme | Model use (subscription, OD-1; notional $) | Stop for the owner after it |
|---|---|---|---|---|---|
| 1 | S0 | TypeScript | No-model hygiene and measurement plumbing; defuse the sample's park first | none | no |
| 2 | S1 | TypeScript | Correctness, resumability, no roles, optional signatures | none | **yes** |
| 3 | S2 | TypeScript | The single green light (P-A, P-G) | none | **yes** (also the go-ahead for R0 and S7) |
| 4 | S7 | TypeScript (R0) → Rust (H, R1–R9) | **Rust rewrite**: pre-wave R0 and tag `ts-oracle`, differential harness, slices R1–R8, cutover R9 (step (a) of the Node removal) (§5.4) | none; ≈ 47–60 Opus session-days (units of agent work, not calendar days; OD-30) | **yes** after R2, R5, R8, R9 |
| 5 | S3 | Rust | Judge measurement (E1, E2) on a copy with the approved freeze applied | ≈ $26 | no |
| 6 | S4 | Rust | New judges, independent evaluator, model tiers, capacity experiments | ≈ $80–170 | no |
| 7 | S5 | Rust | Measurement validity, the high-confidence criterion, real cost measurement, the real sample freeze with `pack-tool` (step (b) of the Node removal) | ≈ $20–30 writing + E9 $35–130 | no |
| 8 | S6 | Rust | Scale and operations | none | **yes** (Stream S final report; the owner's merge, OD-17) |
| — | §5.9 | — | Deferred (Windows/Linux, hardware keys) | — | not in this plan's execution |

Every item below has: **Traces** (old IDs), **Problem**, **Evidence**, **Fix**, **Acceptance**, **IDE impact**, **Depends on**, **Decision** (the §9 answer it implements, or none). Evidence is given as file:line at `e4fdcfd`; re-check it before editing. S7's slices follow the same template, plus **Ports**, **Comparable** and **Tests moved**.

**How to read S3–S6 (written in Rust, OD-29).** Their Evidence lines cite the TypeScript at `e4fdcfd`, where the finding was found. When S3–S6 run, that code lives in the Rust module that ports it, one to one (§5.4 "Crates"):
- `src/core/gates/g2.ts` → `sherpa-engine::gates::g2`;
- `src/core/model/runner.ts` → `sherpa-model::runner`;
- `src/core/policy.ts` → `sherpa-engine::policy`;
- `src/server/rpc.ts` → `sherpa-protocol` (the method table) + `sherpa-server`;
- `scripts/judges.ts` → `cargo xtask judges`;
- `test/*.test.ts` → `crates/sherpa-engine/tests/*.rs`.

Each item's tests are **born in Rust**: integration tests in `crates/*/tests/`, unit tests beside the code, `insta` for texts, `proptest` for properties, `cargo nextest run`. A Fix or Acceptance line that names a TypeScript construct means its Rust port. Every S3–S6 item still runs the IDE impact check (§2.2) and queues its RQ entries.

### 5.1 Wave S0: no-model hygiene and measurement (no behaviour change for users unless stated)

Do **S0-15 first** (the sample parks on 2026-12-24). Then any order that respects dependencies. Continue to S1 after the report.

#### S0-01 Capability flags for engine fixes (dropped by OD-30)
- **Status:** not done. OD-30 removes version-skew handling (§2.3). RQ-01 keeps only the binding work.

#### S0-02 Adopt the 11 audit tests
- **Traces:** all TEST findings; Appendix C.
- **Fix:** copy `docs/followup/audit/correctness.test.ts` to `test/audit/correctness.test.ts` and adapt it as in Appendix C (`it.fails`, finding IDs in the titles, header pointing to `docs/followup/plan.md`; the two C-1 tests rewritten for P-C). The copy under `docs/followup/audit/` stays unchanged as the historical artefact. Keep the scripted harness; no model.
- **Acceptance:** `npm test` green (each `it.fails` passes because the behaviour is still wrong); the file runs in ≤ 5 min on CI; CI timeout raised only for this file if needed.
- **IDE impact:** none.
- **Depends on:** none. **Decision:** none.

#### S0-03 Keep every judge finding (E0, part 1)
- **Traces:** J-0, J-7, J-20, report-m9 §8.4 ("keep each call's own blocking flag").
- **Problem:** `scripts/judges.ts` writes per-case details to `os.tmpdir()` (`:34`) and deletes them with the run log (`:182`); no tuning case can be classified from data.
- **Evidence:** `scripts/judges.ts:34,182,202,219`.
- **Fix:** write one JSON record per file-reading to `<out>/judges/<run>/<case>.json` with: every flag (judge, check, layer, element, `blocks`, `verified`, evidence, raw output reference), the `settle` outcome (kept / discarded-empty-evidence / merged-into `<id>`), the severity and *why it did not block* (one of: advisory by design, evidence not found in this file, element not this file's own, merged with an earlier flag, single sample), the probe's per-call flags, cost per judge, the reading number. **Held-out cases:** write only counts and anonymised per-class tallies, never the per-case record (§2.1.12). Add `--layered` to also report the production layered stop and `mergeFindings` outcome offline (J-20). `<out>` defaults to a git-ignored folder; the run's summary (counts, Wilson intervals) goes to `docs/m<N>/` when the owner accepts a run.
- **Acceptance:** a test runs the harness on two fixture cases with `ScriptedProvider` and asserts the record fields, including a merged flag and an empty-evidence discard; a test asserts that a case marked held-out produces no per-case file.
- **IDE impact:** none (harness only).
- **Depends on:** none. **Decision:** none.

#### S0-04 Record why a finding did not block (no routing change yet)
- **Traces:** J-1 (instrumentation only), J-15 field "why it did not block".
- **Problem:** `settle` (`src/core/gates/findings.ts:62-78`) drops the reason a flag became advisory, and the dedupe at `:72` silently drops later flags of the same `id`.
- **Fix:** add `advisoryWhy?: "by-design" | "evidence-not-found" | "element-not-own" | "merged" | "author-flag"` and `merged?: number` to stored findings (schema of the findings file; additive), computed in `settle` and the judges (`g2.ts` rule/risk, `risk.ts:64-73`). Behaviour unchanged.
- **Acceptance:** unit tests over `settle` reproduce the audit's `settle-demo` cases and assert each reason; existing tests unchanged.
- **IDE impact:** yes (new fields in `finding.list` results and `finding` events): queue RQ "show why each advisory did not block" (closes the IDE guard "advisory without reason").
- **Depends on:** none. **Decision:** none. Note: this touches `schemas/` → G0 re-accept needed before any real run (N-5, §8.2). Batch it with S0-05.

#### S0-05 Effort `xhigh`/`max`, samples and aggregation per role, `maxTokens` by effort
- **Traces:** J-10, J-22.
- **Evidence:** `schemas/config.schema.json:397-401` (effort enum low|medium|high); `src/core/model/types.ts:39`; `src/core/model/runner.ts:191-200` (cache key `model+label+promptHash`); `claude-code.ts:58,71`.
- **Fix:** allow `xhigh` and `max` in schema and types and pass them to both providers; add `roles.<role>.samples` (default 1) and `roles.<role>.aggregate` (`any | k-of-n | majority`, default `any`), samples labelled `#s1..#sN` so each is cached and replayable; when effort ≥ `high`, default `maxTokens` to a documented larger value unless set. Add `samples`/`aggregate` to `roleFingerprint` (`src/core/eval/run.ts`) so G0 sees them. Defaults reproduce today's behaviour byte for byte (sample replay unchanged).
- **Acceptance:** tests with `ScriptedProvider`: N samples make N calls with distinct labels, a re-run hits the cache, `k-of-n` aggregates as specified; `ir replay` and drift on the sample unchanged; `roleFingerprint` changes when `samples` changes.
- **IDE impact:** none on the wire (config only); note in queue if the IDE shows role settings (it does not in v1).
- **Depends on:** none. **Decision:** none (using them in production is §8).

#### S0-06 Make the reviewer's G0 case measure the reviewer
- **Traces:** J-5, freeze proposal "check the label `g2.risk:data:storeIt`".
- **Problem:** `evals/cases/notes-risk-seeded.yaml` is caught by `usecase/unmapped-error` and `usecase/unused-error` at layer 1; G0 skips layer 1 for risk cases, so the reviewer's only measurement has marginal value 0 by construction.
- **Fix:** rewrite the case so its edit passes layer 1 (run `ir check` on the edited copy in the case's own test); write ≥ 10 new **layer-1-clean** cross-file risk **tuning** cases (e.g. a retry that duplicates an insert when the port says nothing about idempotency; a timeout with no stated effect; an `apply` in a terminal state swallowed by a feature mapping). Each case file gets a test that applies its edit and asserts `ir check` finds nothing.
- **Acceptance:** the new tests pass; G0's case list shows the cases; no model run (labels are written, not measured: measuring is E7).
- **IDE impact:** none.
- **Depends on:** none. **Decision:** OD-2 (held-out cases are written by a blind agent; these are tuning cases and may be written now). Each new case declares the tier it targets (P-F) only once S4-12 exists; until then, none.

#### S0-07 Load once: remove the O(n²) reads
- **Traces:** S-1; also `flow.status`'s `reviserQuestions` (`src/core/flow/flow.ts:216-221`) and `checkWaiting` reload per call.
- **Evidence:** `src/core/metrics.ts:155-158` (`allQuestions` per IR), `src/core/questions.ts:104-105` (`Workspace.load` per call), `api.ts:466,1016,1118,1311`; 140 `Workspace.load` call sites, no cache. Measured: `status` 1.4 s (sample) → 52 s (+50 features), `workspaceState` 64 s / 747 MB; change-cost check 29 s before each flow step at +25.
- **Fix:** hoist `allQuestions` out of the per-file map and index by `subject.id`; pass one `Workspace` through each use case; compute change cost from `runs/<CH-n>.jsonl` alone (as `costOfChange` already does, `change/change.ts:265-273`) instead of `metricsOf` in `changeBudget`/`changeCaps` (`api.ts:1013-1019,1307-1315`); index `files` by ID; optionally a `Workspace` cache keyed on `stampsOf` stamps, invalidated on write.
- **Acceptance:** a benchmark test (synthetic +25 drafts built by a script, no model) asserts `status` and `workspaceState` call `Workspace.load` a bounded number of times (count with a spy) and finish under a generous bound on CI; results identical to before on the sample (snapshot).
- **IDE impact:** behaviour only (faster); queue RQ "relax the debounce/refresh guard" (behaviour `"reads-linear"`).
- **Depends on:** none. **Decision:** none.

#### S0-08 Keep the server's event loop free
- **Traces:** S-2.
- **Evidence:** `src/server/rpc.ts:1030` (reads awaited inline; engine functions synchronous); `tick()` `rpc.ts:922-940`; measured 9.4 s stall of a trivial call at 14 IRs.
- **Fix:** after S0-07, run `reads: true` methods that load the workspace in a `worker_threads` pool (or at least yield between files), so cancels, progress events and pings are served during a long read; `tick` skips a beat while the previous one runs. Keep result shapes.
- **Acceptance:** a server test sends `workspace.state` on a +10 synthetic project and `rpc.methods` 5 ms later; the second answers in < 200 ms; a `rpc.cancel` of a running long write is acknowledged while a read runs.
- **IDE impact:** behaviour (reads really "answer at once"); queue RQ "drop the 'engine busy' heuristics that assumed blocking" (behaviour `"reads-off-loop"`). The IDE keeps its client-side timeouts.
- **Depends on:** S0-07. **Decision:** none.
- **S7 note (OD-25 move 1, approved 2026-12-14):** **deferred into S7-R8; not done in TypeScript.** The `worker_threads` pool is a Node-only mechanism, and the Rust server replaces it by running reads on its blocking pool (§5.4). This item's acceptance test is written in Rust at S7-R8 and must pass on the Rust server, and the capability `"reads-off-loop"` is added there. RQ-03 is produced by S7-R8.

#### S0-09 One approval predicate for status and gates
- **Traces:** S-12.
- **Evidence:** `src/core/api.ts:452` and `metrics.ts:193` use `approvals.find(...)` with no signature/role check; G1 uses `findApproval` (verified). On the sample (unsigned, unratified records) `status` shows four G2 approvals the gates do not count.
- **Fix:** one predicate, `findApproval`, wherever a client is told something is approved. Today it verifies signature and role; after S1-01 and S1-17 it verifies the binding to the packet hash (and the SSH signature only when the project enables signing). Cache verification per record hash. Add `recorded: id` beside `g2`/`g3` when a record exists but does not count, so nothing silently disappears.
- **Acceptance:** a test on a sample copy: `status` reports `g2: null, recorded: <id>` for the unsigned record and the verified id after `approvers simulate` + approval.
- **IDE impact:** yes (field meaning changes, plus a new field): queue RQ "remove the 'recorded (unverified)' guard; show `recorded` explicitly". Capability `"status-verified-approvals"`.
- **Depends on:** none. **Decision:** none.

#### S0-10 Machine values out of generation inputs
- **Traces:** S-9.
- **Evidence:** `src/core/settings.ts:163-169`: environment variables override **project**-scope settings (only `identity` needs `SHERPA_IDENTITY_OVERRIDE`); `devices` enters unit keys (`generate/plan.ts:433`); measured: `SHERPA_IOS_DEVICES=iphone sherpa replay` exits 1 with 9 iOS files to rewrite. Also `localeCompare` without locale (`generate/plan.ts:121,604`).
- **Fix (OD-19):** project-scope values come only from `.sherpa/config.yaml` unless the command runs with the explicit flag `--allow-env` (CLI and `serve`; reported as `override: true` in `target.show`); byte-order or `"en"` compares in plan ordering.
- **Acceptance:** the measured reproduction becomes a test: with the env var set, `replayRun` is ok; with the override flag, `target.show` reports the override.
- **IDE impact:** small: `target.show` gains `override` for project scope (the IDE shows `target.show` read-only, if at all); note in queue only if the IDE renders sources.
- **Depends on:** none. **Decision:** OD-19 (`--allow-env`).

#### S0-11 Small judge-record fixes
- **Traces:** J-19, J-21.
- **Fix:** `verifyChange` uses the finding's `evidence.verified`, not `severity === "blocking"` (`src/core/change/change.ts:200`); `elementHashOf` keys by element path, not last ID segment (`src/core/gates/g2.ts:604-619`).
- **Acceptance:** a test where a guess is blocking but unverified shows `verified: false` in Verify; a test with a step and a scenario sharing a local ID shows distinct hashes. Check that existing decision records on the sample are not reopened (the sample's hashes must not move; if they would, stop and report).
- **IDE impact:** Verify's `advisory[].verified` changes meaning to the right one; queue RQ if the IDE shows it.
- **Depends on:** none. **Decision:** none.

#### S0-12 The diff gap
- **Traces:** C-16.
- **Fix:** `unifiedDiff` (`src/core/backport/diff.ts:6-7`) drops the phantom trailing empty line. (The exit-4 re-runs of `write` and `interview` moved to S1-00, P-B.)
- **Acceptance:** a test applies an edit within 3 lines of EOF with `git apply --check`.
- **IDE impact:** none on the wire; the IDE builds its own diffs (check that its diff writer has no similar EOF bug: queue RQ "self-check").
- **Depends on:** none. **Decision:** none.

#### S0-13 (moved) Line endings and paths
Deferred by OD-13 (macOS only for now): see **DF-1** in §5.9. Traceability: S-10.

#### S0-14 CI on macOS (the reference platform); Ubuntu kept
- **Traces:** S-10 (part), OD-13, sherpa.md §11.3.
- **Fix:** add a `macos-latest` job to the engine CI for `typecheck`, `test`, `ir check`, `drift`, `ir replay` and the clean-clone replay; make it the reference (blocking). Keep the existing `ubuntu-latest` job as it is, as a cheap portability signal (lead pass suggestion, accepted). No Windows job (DF-2).
- **Acceptance:** both jobs run green on `sherpa/followup`.
- **IDE impact:** none on the wire; the IDE's own CI becomes macOS-only in Stream I (RQ on OD-13).
- **Depends on:** none. **Decision:** OD-13.

#### S0-15 Defuse the sample's 24 December park; a clock for tests (do first)
- **Traces:** N-1 (new), OD-4.
- **Problem:** `examples/notes` brief question `Q-1` parks every IR of the sample from **2026-12-24** (`questions.ts:93-100`, `changeWaitDays` default 10). `checkWaiting` (`questions.ts:190-199`) then refuses `gateApprove` (`api.ts:312-317`), `irFreeze`, `irRevise` and `scenarioPropose` with exit 3 on any real-clock run. Engine tests pass a fixed `NOW`; `sherpa serve` has no clock override, so experiments on copies, the IDE's live tests and every demo break after that date.
- **Fix (OD-4):**
  1. Add `--now <ISO>` to `sherpa serve` and the CLI (and `SHERPA_NOW`), accepted only with a recording or scripted provider, or on a copy outside the repository's own `examples/notes` (refused otherwise, so it cannot backdate acts on the real sample); document it as a test facility.
  2. On every **copy** used for experiments (§8) and IDE tests, answer `Q-1` (or `inbox reopen` it) as part of the copy's preparation script, with the owner's answer text if he gave one, else a reopen.
  3. On the **real sample**: the owner's answer to `Q-1` is recorded (T3, 2026-12-14): **"No, archived notes are not shown anywhere."** (the brief's default). On copies, use the same answer text in item 2.
  Background, as originally written: the owner answers or reopens `Q-1` (OD-4 "now"). Today that act needs a key and an approvers file the sample does not have (`reopenQuestion` takes a key; `docs/followups.md`). So: if the owner has not done it before you start, record his answer as soon as S1-17 makes acts keyless (S1-17 acceptance includes it), and ask him for the answer text in your §0.4 reply. Do not edit `.sherpa/` files by hand and do not change the sample's `changeWaitDays`.
- **Acceptance:** a test starts the server via the CLI path with `--now 2026-12-15` on a copy and approves G1 after the real-clock parking date; refusal test with a real provider configured; the copy-preparation script leaves `Q-1` not parked.
- **IDE impact:** yes: the IDE's harness passes `--now` and prepares copies the same way; queue RQ with acceptance "IDE live suite green with the system clock after 2026-12-24".
- **Depends on:** none. **Decision:** OD-4.

#### S0-16 `policy.show` is a read
- **Traces:** sherpa.md Appendix A #30, IDE plan follow-up candidate 11.
- **Fix:** add `reads: true` to `policy.show` (`src/server/rpc.ts:198`) after checking `api.policyShow` writes nothing.
- **Acceptance:** protocol regenerated; a test that `policy.show` answers while a write is queued.
- **IDE impact:** flag change visible in `rpc.describe`; the IDE's binding snapshot must be refreshed: queue RQ.
- **Depends on:** none. **Decision:** none needed (a pure flag fix; record it as a decision that cites Appendix A #30). Under P-E the policy becomes the high-confidence criterion (S5-06); this item only fixes the flag.

#### S0-17 Docs truth pass
- **Fix:** `docs/sherpa.md` §11.3 still says the owner must approve the freeze proposal; 0165 approved it, and OD-4 says the real freeze comes later (S5-08). Appendix A suspect 2 says `signResult` records `made` "as it freezes"; it does so **in memory** and persists it only at the end or in the catch (`result.ts:406-428`), which is why C-4 exists; correct the text (S1-03 makes it true). Note in §11 that the owner's decisions of 2026-12-14 (P-A…P-G) are being implemented, with a pointer to `docs/followup/plan.md`, so the document does not describe roles and multiple signatures as the target.
- **Acceptance:** the doc diff; no code change.
- **IDE impact:** none.

#### S0-18 (reserved)
Not used (the platform CI item is S0-14).

#### S0-19 Project profiles in G0's fingerprint
- **Traces:** sherpa.md Appendix A #23; OD-19.
- **Evidence:** `fingerprint()` covers only the engine's `profiles/` (`src/core/eval/run.ts:80`), not `.sherpa/profiles/`.
- **Fix:** add the project's `.sherpa/profiles/` tree hash to the `profiles` group (shared, all roles).
- **Acceptance:** a test changes a project profile and sees `eval --blocked` list every role.
- **IDE impact:** none. **Depends on:** none; batch with S0-04/S0-05 (one G0 re-accept, §8.2). **Decision:** OD-19.

### 5.2 Wave S1: correctness and trust

Goal: the 11 audit tests turn green (the C-1 pair rewritten for P-C), plus the READ findings of the same family; roles removed (P-C); signatures optional (P-D); every long step resumable (P-B). Protocol 2.0.0 starts here (§2.1-15). In S1, "Result" means today's Result packet and its apply; S2 turns it into the green light, and every S1 fix carries over to it (the apply of S1-02 is the apply after the green light). Stop at the end of S1 for the owner.

#### S1-00 Everything resumes: the kill-mid-step harness
- **Traces:** P-B; C-15; C-16 (exit-4 re-run of `write`/`interview` unverified); S-3 (crash during `writeFileSync`).
- **Problem:** only staged steps (`result-packet`, `verify`) are known to re-run safely after exit 4; `write` and `interview` write drafts and transcript turns as they go; a crash mid-write can leave truncated YAML; a person's bytes can survive only in a per-machine cache (C-15).
- **Fix:** a test harness that runs a long step with the scripted provider and kills it at every model call and every file write in turn (an injected throw, and for the server path a real `SIGKILL` of a child process), then resumes with `flow.next` (or the command again) and asserts: finished work kept, nothing duplicated (drafts, transcript turns, operations, approvals, run-log entries), no half-written file, the same final state as an uninterrupted run. Apply it to every long step: interview, brief writer, G1, IR writer, scenario writer, reviser, Verify, diff reader, checks on code, packet staging, the green light's apply (S1-02), generate, G3, G4, `ready`, the harness of §8 (an experiment resumes from its stored records, S0-03). Fix what it finds (typically: idempotent operation IDs, write-then-rename, mark-before-side-effect). Requested interruptions (`rpc.cancel`, the person closing the IDE) use the same path.
- **Acceptance:** one kill-mid-step test per long step listed, all green; a CI step runs them (they are scripted, no model).
- **IDE impact:** behaviour (resume always works); queue RQ "after an engine crash or restart, offer Resume on the flow; never assume a step failed for good". Capability `"resumable"`.
- **Depends on:** S1-04 (atomic writes, lock) for the file part. **Decision:** P-B.

#### S1-01 Remove roles (P-C)
- **Traces:** C-1, S-6 (the role half), C-16 (`answerProblem` roles), S-8 (separation of duties), 0080 (port owner signs the port: superseded). **Audit tests:** C-1a, C-1b (rewritten, Appendix C).
- **Evidence:** roles are `owner | port-owner:* | platform-expert:*` (`src/core/approvers.ts:17`); `rolesFor`/`approvalRolesFor` (`approvers.ts:138-153`); `changeRoles` (`backport/loop.ts:39`); role checks in `recordApproval`, `signAnswer`, `decideFinding` (`answerRoles`), `decideException` (`["owner"]`), `signResult` (`result.ts:398-401`). The C-1 failure exists because the Result's signer role differs from the roles its approvals need.
- **Fix:** remove the role model from the target design: people in an (optional, S1-17) approvers file have no roles; every act checks only that it is bound to the packet shown (and, when signing is enabled, that the key verifies). Delete role parameters from acts and from `waiting` (`who` becomes `"person"` or `"machine"`); old records that carry roles need not load (OD-30): the sample's and fixtures' records are rewritten if needed. Supersede 0080 and the role parts of 0046/0049/0052 in a decision. Update `docs/sherpa.md` §2.8.
- **Acceptance:** rewritten C-1a/C-1b green (Appendix C: a token Result and a backport Result started by any person apply fully or not at all; no role error exists); grep shows no role check left in `src/core`; old records with roles still load.
- **IDE impact:** yes (wire change): `waiting.who` values change; `approvers.list` loses roles; the IDE's role pre-check and "whether its role suffices" UI disappear. Queue RQ; behaviour name `"no-roles"`.
- **Depends on:** none. **Decision:** OD-6 / P-C.

#### S1-02 Apply after the green light in staging, then swap, or not at all
- **Traces:** C-1, S-6 (partial apply), C-15, S-5 (staged twice), P-A, P-B.
- **Problem:** `carry` (`result.ts:198-287`) applies freezes, regenerated code, the token file and approvals one by one in the project; any failure (a build, a gap, a cancel, a crash) leaves a half-applied state; the person's bytes may survive only in `.sherpa/cache/previous/` (git-ignored; `generate/write.ts:184-188`).
- **Fix:** after the green light (S2-01), run the whole apply (freeze in order, dependents, token edits, the person's code fate, generate on every target, G3, G4) **in the staging copy**; when everything passes, swap the changed files into the project in one recorded step (write-then-rename per file, under the process lock, with a journal `.sherpa/changes/<id>/apply.journal` so a crash during the swap is completed or rolled back on resume, P-B). If anything fails, the project is unchanged and the flow returns to iteration with the failure as a question (P-A); nothing is "partly applied". Reuse the staged tree of the packet when nothing moved (moves part of old S6-03 here). Copy the person's files into `.sherpa/changes/<id>/before-apply/` (committed) before the swap. Update sherpa.md §6.6–6.7 ("a freeze is not undone" no longer applies: nothing is frozen until the swap).
- **Acceptance:** tests: a green light whose second-target generate fails leaves every project file byte-identical and the flow at iteration with a question; a kill during the swap resumes to the complete state (S1-00 harness); C-15 scenario covered.
- **IDE impact:** behaviour: no "partially applied" state exists; failure after the green light appears as a question. Queue RQ; capability `"transactional-apply"`.
- **Depends on:** S1-04. **Decision:** P-A, P-B.

#### S1-03 Reads do not write: pure `flow.status`, persisted `made`
- **Traces:** C-4, S-3; C-16 (stale-record writes). **Audit test:** C-9 (test ID) = C-4.
- **Evidence:** `rpc.ts:249-256` (`flow.status` `reads: true`), `rpc.ts:1030` (reads skip the queue), `api.ts:1260` → `look` → `guard` (`change/base.ts:116-134`) → `saveChange(fallBehind(...))`, which renames approval files (`base.ts:89-110`); `signResult` keeps `made` in memory until its end (`result.ts:406-428`). Test output: the poll during a signed Result makes the flow `behind`, deletes the Behavior signature, voids a Result that then completes.
- **Fix:** (1) `freezeStep` persists `made` to the record after each freeze in the apply branch; (2) `look` computes `behind` with `behindReason` only and never saves; the persistence happens in the next write's `guard`; (3) audit every `reads: true` method for writes (grep `saveChange|writeText|renameSync|writeLock` reachable from them; `resultPacket` writes `shown` and is a long write, fine) and fix or reclassify each; (4) the stale-record writers (`proposeForChange`, `checkChange`, `setIntent`) reload the record before saving and merge, or fail on a changed record.
- **Acceptance:** C-4 test green (poll sees `ready`/result in progress, Behavior kept, nothing voided); new test: `flow.status` on a behind flow returns `behind` and leaves the record and approvals byte-identical; a test asserting no `reads: true` method changes any file under `.sherpa/` (file-tree snapshot before/after on a sample copy, for every read method with fixture params).
- **IDE impact:** yes, large: the IDE's "never poll `flow.status` during a write" guard becomes unnecessary (behaviour `"status-pure"`); `behind` may now appear in `flow.status` before the record says `status: behind` (document it: `behind` present ⇒ only `flow.rebase` is offered, as today). Queue RQ.
- **Depends on:** none. **Decision:** OD-5 (pure read).

#### S1-04 One writer at a time across processes; atomic files
- **Traces:** S-3, C-16 (no process lock).
- **Evidence:** `src/core/store.ts:57-66` (`writeFileSync` in place); no lock anywhere; CLI and `serve` can interleave.
- **Fix:** an advisory lock `.sherpa/.lock` (`O_EXCL`, PID, host, started-at; stale-lock recovery when the PID is gone) taken by every write in CLI and server; the server holds it per queued write, not for its lifetime, so a CLI can run between calls; a write that cannot take it fails with exit 4 ("another sherpa process is writing") and names the holder. `writeText` writes to a temp file in the same folder and `renameSync`s.
- **Acceptance:** tests: two processes writing concurrently serialize (one waits or gets exit 4); a killed writer leaves no truncated YAML (simulate by injecting a throw between write and rename); stale lock recovered.
- **IDE impact:** new exit-4 cause with a message; `workspace` events unchanged. Queue RQ "show 'another process is writing' with the holder; offer retry" and remove the IDE's "detect CLI by `by: outside` during a write" heuristic (behaviour `"process-lock"`).
- **Depends on:** S1-03. **Decision:** none.

#### S1-05 Hold the files of an in-place flow B
- **Traces:** C-2; owner principle (memory of the bilateral flow: hand code is never overwritten without escalation). **Audit tests:** C-2a, C-2b.
- **Evidence:** flow B never calls `hand.declare` (no call from `backport/`, `change/`, `flow/`); `stateOf` gives `edited` (`generate/write.ts:147`); `Implementer.implement` holds only `person | needs-revalidation | in-change` (`generate/implement.ts:383`), so an edited model unit is overwritten from cache (`:405`); `restoreDrift(root, target)` reverts every restorable edited file of the target on `discarded` (`result.ts:233`) and at the end of `absorb` (`result.ts:182`); `diff.patch` is read only by the diff reader (`backport/reader.ts:57`).
- **Fix:** (1) `startChange` in code mode declares `change.files` as `in-change` (through the hand records, as `hand.declare` does) and every Result outcome (absorb, discard, platform-only), close and park clears them; (2) `restoreDrift` gets a `files` filter and `carry` passes `change.files`; (3) every step that reads the code (check, result-packet, result) compares the current bytes of `change.files` with the post-image of `diff.patch` and stops with `waiting {what: "unblock", why: "your edit changed since the flow started"}` when they differ (the person re-starts or confirms); (4) `generate` on a target with an open in-place flow B leaves `in-change` units alone (already true once declared) and says so in its outcome.
- **Acceptance:** C-2a and C-2b green; new tests: a Result of flow Y does not touch flow X's held file; editing the held file after start makes the next step wait with that reason.
- **IDE impact:** yes: the IDE's guards "block `generate`/other Results on a target with an open flow B" and "snapshot before any engine write" become unnecessary (behaviour `"flowb-hold"`) (keep the snapshot for the diff base: that is a separate need, IDE follow-up 5); new `unblock` reason to display; `hand.list` shows the files `in-change`. Queue RQ.
- **Depends on:** S1-04 (lock) recommended. **Decision:** none.

#### S1-06 Exception `freeze` tells the truth
- **Traces:** C-6. **Audit test:** C-4 (test ID) = C-6.
- **Evidence:** `decideException` sets `ready` unconditionally (`backport/loop.ts:389`); a code edit to a domain/port/composition goes to an exception at open (`loop.ts:82-87`); `fateOf` forces `absorbed` for `ready` (`result.ts:93-96`); `absorb` keeps only units whose key changed (`:178`) then `restoreDrift` (`:182`); the text says the edit is absorbed (`:345`).
- **Fix:** in `decideException("freeze")`: with no draft, set `neutral` (fate platform-only or discarded, chosen as for any neutral flow); with a draft in spec mode, set `revised` so Verify runs. In the Result object and text, list **per file** whether its bytes are kept, used as the model's starting point, or reverted (`files: [{path, fate: "kept" | "start" | "reverted"}]`, additive).
- **Acceptance:** C-6 test green (the edit is not reverted silently: either kept platform-only or the packet says "reverted" for that file); new tests for each per-file fate; spec-mode exception freeze goes through Verify.
- **IDE impact:** yes: per-file fates in the Result packet; the IDE warning "exception freeze will revert the edit" can rely on the packet (behaviour `"truthful-fates"`). Queue RQ.
- **Depends on:** S1-05. **Decision:** none.

#### S1-07 A stale packet sends the flow back to restage
- **Traces:** C-5. **Audit test:** C-7 (test ID) = C-5.
- **Evidence:** `flow.ts:129` (`waiting: approve` with `asked.packet`), `:266` (`flowNext` runs nothing while an act waits), `:409` (another hash refused), `:427-433` (`asked` dropped only for a signed, partly applied Result); `signResult` refuses a changed world before signing (`result.ts:396-397`); same for G1 via `gateApprove`.
- **Fix:** in `flowApprove`, when `signResult`/`gateApprove` refuses because the staged hash no longer matches (before any signature), delete `asked` and rethrow with `data.rule: "packet/stale"`; `flow.status` then offers `flow.next` (restage). Also let `flow.next {fate}` restage when `waiting.approve === "result"` and the fate differs (the person changes their mind before signing).
- **Acceptance:** C-5 test green (after the refusal, `flow.status` has `waiting: null`, `next: "result-packet"`, and `flow.next` stages a new hash that can be signed); new tests for G1 staleness after `question.close` and for a fate change before signature.
- **IDE impact:** yes: removes the IDE workaround (advanced `flow.resultPacket` + `flow.result`) and the "restage" guard (behaviour `"stale-packet-restage"`); IDE plan rule 3.7's loop ("read `flow.status` again") becomes correct. Queue RQ.
- **Depends on:** none. **Decision:** none.

#### S1-08 Rebase after an applied Result
- **Traces:** C-3. **Audit test:** C-8 (test ID) = C-3.
- **Evidence:** `fallBehind` voids all `result.approvals`, including G2 of versions in `change.made` (`base.ts:95-104`); `rebase` sends the flow to `scenarios` when a Behavior was lost (`base.ts:149`), then `changeRevise` throws on the frozen IR forever; a new Result skips frozen drafts (`result.ts:206`), so nothing re-approves them.
- **Fix:** in `fallBehind`, do not void G2 approvals of versions in `change.made`; void only G3 approvals and the decision. In `rebase`, when `before` is `result`/`done`, go back to `ready`/`token`/`neutral` (restage the Result for what is left) and never to `scenarios` for IRs already frozen by the flow. Add a repair check: `status` reports frozen versions whose `frozen.approval` has no record in `approvals/` (and `sherpa doctor`-style listing; no auto-fix).
- **Acceptance:** C-3 test green (rebase then finish to `done`; `frozen.approval` exists in `approvals/`); new test for the problem listing.
- **IDE impact:** behaviour; the IDE guard "warn before rebasing a flow whose Result was applied" becomes obsolete with `"rebase-after-result"`; new `status` problem kind to show. Queue RQ.
- **Depends on:** S1-03. **Decision:** none.

#### S1-09 A flow waiting for its Result holds its IR
- **Traces:** C-7. **Audit test:** C-10 (test ID) = C-7.
- **Evidence:** `SETTLED = ["ready","neutral","closed","done"]` (`backport/change.ts:23`), used by the one-flow-per-IR guards (`change/change.ts:259,267`, `backport/loop.ts:66`) and `freezeBlocked` (`change.ts:294-296`). Correction to the audit's fix: `token` is **already** holding (it is not in `SETTLED`); the fix is to **remove** `ready` and `neutral` from the "no longer holds" set.
- **Fix:** split the constant: `RELEASES_IR = ["closed","done"]` for the hold guards and `freezeBlocked`; keep any other use of `SETTLED` that means "loop finished" under its own name. Check every use site.
- **Acceptance:** C-7 test green (second `flow.start` on the same IR refused with "has a change open already"); a direct `ir.freeze` on a held draft refused.
- **IDE impact:** behaviour (new refusals); the IDE's client-side "one open flow per IR" guard can rely on the engine with `"ir-hold"`. Queue RQ.
- **Depends on:** none. **Decision:** none.

#### S1-10 Worktree flows: base and ID from the right tree
- **Traces:** C-8 (worktree part). **Audit test:** C-5 (test ID) = C-8.
- **Evidence:** `baseOf(root, …)` on the main tree (`change/change.ts:57`) before `git worktree add … HEAD` (`:62`); record saved only in the worktree, so `nextId(root)` and `listChanges(root)` guards do not see it.
- **Fix:** refuse `worktree` when `git status --porcelain` shows changes under `.sherpa/` or the target's root (message says why); compute `baseOf` in the worktree after `worktree add`; write a stub record in the main tree (`.sherpa/changes/CH-n.yaml` with `worktree: <path>`, `status` mirrored as `elsewhere`) so IDs and hold guards see it. Make `flow.status` on the stub answer "this flow lives in <worktree>; open a server there".
- **Acceptance:** C-8 test green (either refused with the reason, or not behind and a distinct ID in the main tree); new test for the stub's hold.
- **IDE impact:** yes: new stub status in `workspace.state.changes`; the IDE's own worktree tracking simplifies; queue RQ.
- **Depends on:** S1-09. **Decision:** none (OD-14 later changes the ID scheme).

#### S1-11 The stalled intent flow waits for a person
- **Traces:** C-9; sherpa.md Appendix A suspect 1 (left to the owner); `test/change.test.ts:572` (`it.skip`). **Audit test:** C-3 (test ID) = C-9.
- **Evidence:** `proposeForChange` (`backport/loop.ts:174`) can leave the flow at `behavior` with no draft; `specStatus` maps `behavior` to `revise` for intent flows (`flow/flow.ts:195`), unlike the code branch, which checks "still frozen → check" (`flow.ts:160`).
- **Fix (OD-9):** in `specStatus`, when the IR is still frozen at `behavior`, return `waiting {who: person, what: "answer", act: "flow.answer", questions: [a question explaining that no proposed scenario distinguishes the intent, asking the person to say it again or what should differ]}`; the answer becomes a new intent round (`setIntent` accepts `behavior` with no draft) within `limits.rounds`; past the limit, an exception packet (S2-07 runs first: P-G).
- **Acceptance:** C-9 test green; the upstream `it.skip` in `test/change.test.ts` turned into a passing test; round-limit test.
- **IDE impact:** yes: the IDE's "stall banner" (IDE plan §5.3, detection of two identical failures) becomes unnecessary for this case with `"intent-stall"`; the flow now shows an ordinary intent act. Queue RQ.
- **Depends on:** none. **Decision:** OD-9.

#### S1-12 Keep the text of every packet a person signs
- **Traces:** C-11, S-11 (Result text part), IDE plan follow-up 1b.
- **Evidence:** `change.asked` holds a hash (`backport/change.ts:134`); `ResultRecord` keeps `hash, by, at, signer, signature, fate, approvals, frozen` (`result.ts:400`), not the `ResultObject` nor the text.
- **Fix (OD-8):** when a packet is staged (today: Result, G1, Behavior; after S2: the green-light packet and exception packets), write `.sherpa/changes/<id>/packets/<hash>.md` (text) and `<hash>.json` (object), content-addressed and committed; add the read `flow.packetText {id, hash}`. A recorded act refuses a hash with no stored packet.
- **Acceptance:** tests: stage → file exists with the exact text; `flow.packetText` returns it after a server restart; a historical Result renders from the file.
- **IDE impact:** yes: the IDE no longer re-stages after a restart (IDE plan rule 3.7 fallback) (behaviour `"packet-text"`); new method to bind. Queue RQ.
- **Depends on:** S1-07. **Decision:** OD-8.

#### S1-13 Token Result applies edits, not a stale file
- **Traces:** C-12.
- **Evidence:** `tokenEdit` captures the whole token JSON as `after` (`change/token.ts:107,121`); `carry` writes it verbatim (`result.ts:229`); `changeStart` writes the token file temporarily (`token.ts:109-119`).
- **Fix:** at Result time, re-read the token file, apply `token.edits` (per-token before → after), refuse with `data.rule: "token/changed"` if a `before` no longer matches; do the template proof in a copy, never in the project.
- **Acceptance:** test: a second token change on another feature merged between start and Result survives; a conflicting change is refused.
- **IDE impact:** new refusal; the IDE guard "no two token flows at once" becomes obsolete with `"token-merge"`. Queue RQ.
- **Depends on:** S1-02. **Decision:** none.

#### S1-14 Close reverts the draft; park is a real, resumable state
- **Traces:** C-14; sherpa.md Appendix A #25.
- **Evidence:** `decideException` changes only the status (`loop.ts:384-393`); `close` and `park` both give `closed`; the bumped draft stays and blocks later code flows (`loop.ts:65`) or is adopted by a spec flow.
- **Fix (OD-15):** `close` reverts the draft to its last frozen version through a recorded operation and releases the IR. `park` sets a new status `parked`: the draft stays reserved to the flow, the flow can be resumed (`flow.resume {id}` or `flow.next`), and any other flow or `ir.*` write that touches that IR gets a warning (in its result and in `flow.status` of the other flow) naming the parked flow; adoption of the parked draft by another flow is refused. P-G (S2-07) runs before either is offered.
- **Acceptance:** tests: close leaves the IR as its last frozen version; park → another flow on the IR gets the warning and cannot adopt the draft; resume continues from where it parked (S1-00 harness).
- **IDE impact:** new status `parked`, new resume act, warnings. Queue RQ.
- **Depends on:** S1-05. **Decision:** OD-15.

#### S1-15 (merged into S1-02)
C-15 is covered by S1-02's `before-result/` copy.

#### S1-16 Cumulative cost, always visible (no default cap)
- **Traces:** C-13, S-14, sherpa.md Appendix A #7; OD-11.
- **Evidence:** `changeBudget`/`changeCaps` return when `budgets.change` is absent (`api.ts:1013-1019,1307-1315`); `run/ir/gate` budgets are counted per RPC call; the staging copy skips `runs/`, so staged spending is invisible to the runner.
- **Fix (OD-11):** no default cap. Make spending visible and cumulative: `flow.cost` and every `progress` event carry the change's running total (including staged runs, passed into the staging runner); `status` shows per-change totals; caps stay available as optional config and, when configured, are checked before every step and use the high-risk pair for a high-risk IR (closes Appendix A #7 consistently). Caps are decided after S5-07.
- **Acceptance:** tests with `ScriptedProvider` costs: staged spend appears in `flow.cost`; configured caps stop every step kind; no cap applies when none is configured.
- **IDE impact:** cost fields in `progress` and `flow.cost`; queue RQ "show the running total on the flow panel".
- **Depends on:** S0-07. **Decision:** OD-11.

#### S1-17 Approvals as recorded acts; SSH signing opt-in (P-D)
- **Traces:** S-8 (key part), `docs/followups.md` (real signatures), N-1 (the real sample's `Q-1`).
- **Evidence:** every approval and answer is SSH-signed (`signing.ts`, `gates/approvals.ts`, `answers.ts`); `signingKey` falls back to settings then `~/.ssh/id_ed25519` (`signing.ts:87-89`); acts need an approvers file, which the sample does not have; the G0 baseline is signed by an owner (`eval/run.ts:651-654`).
- **Fix (OD-10 / P-D):** an approval or answer is a record `{act, packet hash, at, author}` stored in the change record (and the approvals folder as today), committed; `author` comes from `git config user.name/email` of the machine (and the commit that adds it). Project option `signing: none | ssh` (default `none`); with `ssh`, today's signing applies, with an explicit key or the person's settings key, never the `id_ed25519` fallback, and `keySource` recorded. The approvers file becomes optional (only for `ssh`). `findApproval` (S0-09) checks the packet binding, plus the signature when `ssh`. G0 baseline acceptance becomes a recorded act. Decide, in the decision file, how the sample's pre-M6a unsigned approvals are treated (they carry a `by` string and no packet binding: they do **not** count; the real freeze S5-08 replaces them). Then record the owner's `Q-1` answer or reopen on the real sample (S0-15 step 3).
- **Acceptance:** tests: with `signing: none` a flow runs to `done` with no key and no approvers file, and every act records the git author; with `signing: ssh` and no key the act is refused with exit 5 naming the setting; `Q-1` is no longer parked on `examples/notes` (if the owner gave the answer).
- **IDE impact:** yes (wire change): `key` becomes optional and meaningful only with `ssh`; `capabilities.signing` reports the project mode; the IDE drops "no approvers file → signing disabled" and the simulated-signer advice. Queue RQ; capability `"signing-optional"`.
- **Depends on:** S1-01. **Decision:** OD-10 / P-D, OD-4.

#### S1-18 No direct IR edit by a person (T9)
- **Traces:** owner decision T9 (2026-12-14); IDE plan 0.4 point 9; `docs/ide/design-alignment.md` 4b P1.
- **Problem:** the engine lets a person edit an IR element directly (`ir.edit`, recorded as theirs) and start flow A from that edit. The owner wants every IR change to come only from one of the two flows (spec: the IR writer from the brief and the intent; code: the backport from the diff).
- **Fix:** ask the owner first. The options are: remove `ir.edit` from the protocol; restrict it to the engine's own pipelines; or keep it CLI-only for maintainers. Then drop flow A's direct-edit entry, or limit it accordingly. **Rename and quick-fixes become spec flows (decided):** add a refactor intent to `flow.start {mode: spec}`, for example `{refactor: {kind: rename, element, to, derived?}}` or a quick-fix id. The engine applies it with today's `ir.rename` logic, with no model call, as the flow's IR step; then the usual gates and the single green light run. Add the dry run and derived names (IDE plan §11 candidates). Remove the direct `ir.rename` from the protocol, or keep it CLI-only for maintainers (ask the owner). Update `docs/sherpa.md`, `docs/ide-guide.md` and the protocol doc.
- **Acceptance:** tests showing a person's direct edit is refused (or limited as decided); flows A and B unchanged.
- **IDE impact:** the IDE already hides the edit (0.4 point 9). Queue an RQ to delete the unused view-model and client code and to regenerate the bindings.
- **Owner decision:** T9 (rename and quick-fix as spec flows decided 2026-12-14).

**S1 exit:** all 11 audit tests are `it` and green; `npm test`, CI commands, and the sample's replay green; stop report. The oracle of the port therefore carries none of the audited defects (OD-29).

### 5.3 Wave S2: the single green light (P-A, P-G)

Goal: every flow has exactly one human approval, the green light at the spec→code boundary; everything a judge could not settle reaches the person as a question during the iteration before it; after it only programs decide. This **replaces** the audits' signer-awareness design (per-element acknowledgement, sub-signatures for exception IRs, an artifact cap per Result: old S2-02, S2-03, S2-06), which is dropped (Appendix A). Stop at the end for the owner.

#### S2-01 One human approval per flow: the green light
- **Traces:** P-A (OD-3); C-10, S-5, J-13, J-14 (one signature over a count-only fan-out); 0170/0171 (today's acts).
- **Evidence:** today a flow asks for up to five signed acts: the brief at G1 (`flow.ts:238`), the intent (`flow.intent`), Behavior per round (`flow.ts:177`), exception decisions (`flow.decide`), the Result (`flow.ts:129`, `result.ts:391-404`), plus G3 approvals recorded under it.
- **Fix:** restructure the flow facade around one act:
  1. **Iteration** (phases `interview`, `brief`, `diff`, `backport`, `ir`, `g2`): the person answers questions, states intents, confirms the brief and the scenarios; each is a **recorded answer** (P-D), not an approval. G1 becomes a program gate plus the brief's questions to the person; Behavior becomes a confirmation inside iteration (the scenarios shown, the person confirms or corrects; corrections are answers). Findings become questions (S2-02, S2-03).
  2. **The green light** (new phase `green-light`, `waiting {what: "green-light", act: "flow.greenLight", packet}`): proposed only when S2-06's criterion holds; the person gives it with `flow.greenLight {id, packet}` (a recorded act bound to the packet hash, P-D). It freezes the change's IRs (and the dependents it bumps) and authorizes generation.
  3. **After it** (phases `generate`, `g3`, `g4`): programs only (S2-05), applied transactionally (S1-02).
  Remove `flow.approve` for brief/Behavior/Result and the Result signature; no alias is kept (OD-30). **S7 note (OD-25 move 3, approved 2026-12-14):** in the same change, also remove S7-R0-09's list (the 21 deprecated `change.*` aliases and `sherpa change …` of 0171, `tools.gradle`, `approvals.ratify`, role parts of `approvers.*`, `e1.table`, `scripts/change.ts`, `scripts/e1.ts`) here, not in R0. No migration of open flows or old records (OD-30): records in the sample and fixtures are rewritten to the new shape if they need it. Rewrite sherpa.md §1.3–1.5, §6 and the IDE guide.
- **Acceptance:** tests: flow A (new app, intent, new feature, direct edit) and flow B (backport, token, neutral) each reach `done` with exactly one recorded approval (assert on the change record and the approvals folder) and only recorded answers otherwise; protocol regenerated.
- **IDE impact:** large: the IDE's flow driver, inbox and packet drawer change (one green-light drawer; confirmations as questions). Queue RQ; capability `"green-light"`.
- **Depends on:** S1-01, S1-02, S1-12, S1-17. **Decision:** P-A (OD-3).

#### S2-02 Findings become questions during iteration
- **Traces:** J-1, J-13, J-19, S-7 (part); OD-7 via P-A; old S3-03 (moved here).
- **Evidence:** `settle` severity rule (`findings.ts:74`) and dedupe (`:72`); rule `verified` needs own element and quote in this file (`g2.ts:254-255`); reviewer `verified` needs own element (`risk.ts:64,73`); fact/coverage/trace `blocks: false` (`g2.ts:225,280,309`); `decideFinding` refuses non-escalated findings (`findings.ts:208`).
- **Fix:** every finding that does not block today (advisory by design, unverified evidence, element in a required file, merged) becomes a **question to the person** during iteration, addressed to the file whose element it names (a required file's question goes to that file, which reopens it only if the person's answer changes it). Dedupe "blocking wins, else first", with `merged` count. Each question carries the judge, the check, the element, the evidence, `advisoryWhy` (S0-04) and a proposed answer. The person's answer is an ordinary recorded answer: "the IR is right because …" (dismiss with what answers it, as 0161 does for guesses: it feeds calibration), or "change it" (the reviser revises). Noise control: E2 (S3-02) measures how many questions this creates per file and how many are false on sound files; until then, all are asked (conservative, P-E). Blocking findings keep blocking as today.
- **Acceptance:** tests over `settle`/`mergeFindings` and a scripted G2: each former advisory class produces a question on the right file; answering it closes it and records calibration; dedupe test.
- **IDE impact:** many more `waiting.questions`, on files other than the flow's; the inbox groups them by subject. Queue RQ.
- **Depends on:** S0-04, S2-01. **Decision:** OD-7 (via P-A).

#### S2-03 Coverage named at the element, and asked of the person
- **Traces:** J-2, S-7 (coverage part), policy P4 disagreement (`policy.ts:105-109`); old S3-04 (moved here).
- **Evidence:** `g2.ts:261-283` (features only, `element: file.id`, `blocks: false`).
- **Fix:** the coverage call returns the element where the requirement should live; the finding is named after it and becomes a question at that element (S2-02); extend coverage to domain and port files for the brief statements they carry. Prompt change → G0 for the verifier (§8.2).
- **Acceptance:** scripted tests; G0 case `notes-verifier-labels` updated; P4 and the gate agree on a sample copy.
- **IDE impact:** coverage gaps arrive as questions anchored at elements. Queue RQ (with RQ of S2-02).
- **Depends on:** S2-02. **Decision:** P-A.

#### S2-04 The green-light packet says what was clarified and where each choice came from
- **Traces:** P-A ("shows briefly what was clarified"); J-15 (digest idea, reshaped); C-10, S-5 (blast radius in words).
- **Fix:** the green-light packet object (hashed, persisted by S1-12) holds, in this order and briefly: what the change does (intent in the person's words); **what was clarified during iteration**: each question asked and its answer, with its **provenance** (the person's answer, the brief statement, a team rule or convention, the decision log, a pack rule, a program's evidence); what will be frozen (IRs and dependents with versions) and generated (targets, unit counts); what the programs after the green light will check (G3/G4 layers); the evaluator's verdict and its failing conditions, if any (S2-06); "what no judge read" (elements with no origin, compositions; J-3, J-6). **Open questions must be zero**: the green light is never proposed with an open question. Text passes `packet/language`; identifiers in references only.
- **Acceptance:** packet tests: each section present; provenance per clarified item; hash changes when an item changes; refused staging with an open question.
- **IDE impact:** new packet shape; the green-light drawer renders it. Queue RQ.
- **Depends on:** S2-01, S2-02. **Decision:** P-A.

#### S2-05 After the green light, programs only; failures return to iteration
- **Traces:** P-A; C-10 (G3 not bound to what was staged; approvals not linked to the decision); D-12 of `docs/review/4-decisioni.md` (G3 by policy).
- **Evidence:** G3 at apply is checked only against the code hash (`result.ts:262-272`), and recorded as a person's approval under the Result signature; approval records carry no link to the decision (`gates/approvals.ts:112-126`).
- **Fix:** G3 and G4 become **program verdicts**: recorded with the green light's ID, the code hash and the staged G3 packet hash (a mismatch at apply is a failure, not a signature question); no human G3 approval exists any more. Every record made under a green light carries `decision: {change, greenLight}`. Any failure after the green light (generation gap, build, test, G3 layer, G4 layer, hand-code escalation that needs a person) returns the flow to iteration with a question that explains the failure and proposes what to change (the spec, the hand code, or the pack); nothing is applied (S1-02). The hand-code escalation acts (`hand.decide keep|accept|adapt`) become such questions.
- **Acceptance:** tests: a failing G3 layer after a green light leaves the project unchanged and the flow at iteration with the explanation; every verdict record names the green light; the hand-code escalation path ends in a question.
- **IDE impact:** no G3 approval act; failures appear in the inbox as questions. Queue RQ.
- **Depends on:** S1-02, S2-01. **Decision:** P-A.

#### S2-06 When sherpa proposes the green light
- **Traces:** P-E (OD-18), P-A; policy in shadow (sherpa.md §5.8).
- **Fix:** a function `greenLightReady(change)` that holds when: no open question on the change's IRs; every deterministic G2 layer passes; Verify passes; and the high-confidence criterion holds. Until the independent evaluator exists (S4-11) and the criterion is measured (S5-06), the criterion is **conservative**: every judge finding has been turned into an answered question (S2-02) and the policy (in shadow) reports no failing condition other than "not measured"; otherwise sherpa asks the person more (it shows the failing condition as a question: "the evaluator could not confirm X; is it intended?"). The policy never approves (P-E).
- **Acceptance:** tests over the function with scripted states; a flow does not offer `flow.greenLight` while it fails.
- **IDE impact:** `waiting` explains why the green light is not yet proposed. Queue RQ.
- **Depends on:** S2-02. **Decision:** P-E.

#### S2-07 Cross-platform resolution before an exception
- **Traces:** P-G (OD-15); C-6 (exception freeze); `backport/loop.ts:82-87` (non-feature edits go to an exception at open); report-m9's pack question ("what a cancelled port call throws").
- **Fix:** before a code flow becomes an exception (today: code of a non-feature file, several features, past the round limits, or a platform-only edit), sherpa iterates with the person: the diff reader states the behaviour the edit adds in platform-neutral words; sherpa proposes an IR expression of it that agrees on every target (e.g. the iOS haptic on save → "tactile feedback on save" in the feature, mapped by each pack: `UIImpactFeedbackGenerator` on iOS, `HapticFeedbackConstants` on Android); if the IR or pack vocabulary lacks it, it proposes a pack/schema extension (a separate change that goes through G0, §8.2). The person accepts (the flow continues as a backport with the proposal) or refuses / declares it platform-specific (then platform-only or the exception packet, as today, with `close`/`park` of S1-14).
- **Acceptance:** scripted tests: a platform-only edit with a neutral equivalent gets the proposal as a question; refusal leads to platform-only; a vocabulary gap produces a pack-extension proposal recorded as a follow-up, not applied silently.
- **IDE impact:** a new question kind with a proposal (IR snippet + per-platform mapping). Queue RQ.
- **Depends on:** S2-01, S1-06. **Decision:** P-G (OD-15).

#### S2-08 Measure the person at the green light (people, not models)
- **Traces:** J-14 (`docs/m6/readability/answers.md` unfilled; D-19 calibration packets not in `src/`).
- **Fix:** seed the inbox of a copy with green-light packets that contain planted problems and finish the M6b readability test with real people; record how often the person catches what the judges and the evaluator missed. No model spend; people's time (participants named by the owner).
- **Acceptance:** a report with counts.
- **IDE impact:** none (it may use the IDE as the reading surface after Stream I).
- **Depends on:** S2-04. **Decision:** P-A.

#### Dropped from the audits' design (P-A)
Old S2-02 (per-item acknowledgements), old S2-03 (sub-signatures for exception IRs), old S2-06 (cap on artifacts per signature) are dropped: there is one green light, given after the questions are answered, and nothing after it is signed by a person. Old S2-04/S2-05 are folded into S2-05; old S2-01 into S2-04; old S2-07 is S2-08.

**S2 exit:** every flow entry reaches `done` with exactly one recorded human approval; the green-light protocol in place (including OD-25 move 3's removals); `npm test`, CI commands and the sample's replay green; stop report. **Stop for the owner**, who gives the go-ahead for S7 (R0 first). S2-08 involves people, not code; if it is still running, it may finish during S7 (OD-29).

### 5.4 Wave S7: the Rust rewrite (after S2, before S3)

**Goal.** Replace the TypeScript engine (`src/`, Node ≥ 22), as it stands after S2 and R0, with a Rust engine that has **exactly the same functionality**: the same CLI commands and exit codes, the same `sherpa serve` JSON-RPC methods, results and events (as S2 left them), the same files written with the same content, the same prompts sent to models, the same tool invocations. **Same functionality, not same bytes (OD-30):** YAML and JSON are compared as parsed data, and formatting is free. Byte identity is required only where behaviour depends on bytes **within one engine's own run**, for example a hash a gate computes and later recomputes and compares. **Canonical hashes are the one cross-engine identity (OD-31):** Rust computes exactly the oracle's canonical-JSON hashes (unit keys, lock body and input hashes, packet and approval hashes). This is a matter of determinism, not compatibility. Then delete the Node engine from the repository, from CI and from every document (step (a), S7-R9). The packs' `.mjs` scripts are the last Node need; they go in S5-08 (step (b)). S7 belongs to Stream S; S3–S6 follow it, written in Rust, and the owner's single merge (OD-17) comes after S6. Stream I then re-aligns the IDE against the Rust binary (§6).

**Sources.** Two independent proposals written for the owner on 2026-12-14 (the architecture proposal: crates, libraries, nine spikes; the migration proposal: slices, differential harness, test inventory, cutover, cleanup), plus a lead pass that settled their disagreements and re-ran spikes. Where this section and a proposal disagree, this section wins. Its owner decisions are **OD-20…OD-30** (§9), all answered 2026-12-14. OD-29 placed S7 after S2, and OD-30 removed every compatibility and byte-identity requirement across the cutover, as recorded below.

**Naming.** In this section and in the notes elsewhere, `R0-nn` is short for `S7-R0-nn`, and `H`, `R1`…`R9` for `S7-H`, `S7-R1`…`S7-R9`.

#### S7 position and order (read this first)

- **Order (OD-29): S0 → S1 → S2 → S7 (R0 … R9) → S3 → S4 → S5 → S6 → Stream I.** **Amended (OD-33):** S7 → S3–S6 build → Stream I → S3–S6 measure.
- **Equivalence from R4 (OD-32):** see S7-H, "Equivalence from R4".
- **The port starts from a tagged commit.** Its oracle is the engine at **S2 exit plus R0**, tagged **`ts-oracle`** on `sherpa/followup`. It is not today's `develop`, and not an S6 engine. By then the oracle already has:
  - the S0 hygiene;
  - the S1 correctness fixes (all 11 audit tests green, roles removed, signatures optional, transactional apply, process lock, kill-mid-step tests);
  - the S2 flow (one green light).

  From that tag on, the TypeScript engine changes only by the bug-for-bug rule (S7-H).
- **Why this order (OD-29):**
  - the oracle is free of the audit bugs, so they are not ported bug for bug;
  - the flow redesign is stable before it is ported;
  - S3–S6 are written **once**, in Rust: no TypeScript version of the judge experiments, the new judges, the evaluator, tiers, measurement or scale work is ever written.
- **What it costs (said plainly):**
  - S0–S2 are written in TypeScript and then ported. That is about +3–4k lines on today's 25.5k, so an oracle of ≈ 28–30k lines and ≈ 680 tests, and roughly **6–9 of S7's session-days**. It is not wasted: the TypeScript version is the tested specification the port is proven against.
  - The judge experiments (E1–E10, S3–S5) and the real-sample freeze wait until the rewrite is done.
  - `pack-tool` is written in Rust in S5-08, so **the Rust engine still runs the packs' `.mjs` scripts through `{node}` from R4 until S5-08**. Node stays a runtime need for commands that run pack scripts on real tools (G5 release checks, library builds, `sherpa run` launch/package, the `declared` facts), and for the macOS tests that run them. Tests with `SHERPA_TOOLS` stand-ins need no Node.
  - Effort: OD-30 removes the YAML emitter parity, the Document-model port, JS formatting and ICU parity, mixed chains and legacy-input support. S7 is now estimated at **≈ 47–60 session-days**, under the accepted envelope of 55–70 (OD-27).
- **The OD-25 moves under OD-29** (all approved 2026-12-14):
  1. S0-08 is deferred into S7-R8, and S6-07's cache is decided by measurement in Rust (S7-R2 measures; S6 builds it only if needed).
  2. Reshaped by OD-29 and OD-30. **R0-07 shrinks to "deterministic code-point order"** in TypeScript before the tag. The purpose is that ordered lists in results compare equal as data, not that any file stays byte-identical. **R0-08 (`pack-tool`) leaves R0**: it is written directly in Rust in S5-08.
  3. R0-09 (deprecated aliases, role-era methods, dead scripts) is deleted in S2; no alias is kept (OD-30).
  4. R0-10 (an engine version for diagnostics, F-11) is written in Rust in S6-10.
- **No behaviour change during S7.** Any improvement found while porting becomes an item for after the cutover (`BUG-nn` ledger, S7-H), done in S3–S6 or later. The only intended changes land in TypeScript **before** `ts-oracle`: the R0 items (including byte order) and the S2 removals.
- **Model use:** S7 makes no model call. Tests use recordings and the call capture. Prompts may differ in the formatting of embedded YAML/JSON, so G0 is accepted again on the Rust engine, once, at S3-01 (it was planned there already); S7 itself spends nothing.
- **Stops:**
  - after **R2** (go/no-go on CEL semantics and on the interpreter's vectors and walks as data). **If the rewrite stops here (proposed default, owner may change):** `sherpa/rust` is not merged, and S3–S6 resume **in TypeScript** from `ts-oracle` on `sherpa/followup`, in the order S3 → S4 → S5 → S6. S0-08 and S6-07 are then done in TypeScript; `pack-tool` is written in TypeScript in S5-08; Stream I aligns with the TypeScript engine;
  - after **R5** (every no-model command at parity);
  - after **R8** (go/no-go to delete the Node engine);
  - after **R9** (Node engine gone; go-ahead for S3 on the Rust engine).

  R0 and H end with a report but no stop.
- **Every S7 slice runs the IDE impact check (§2.1-1, §2.2) at its end**, like every other Stream S item, and queues its RQ entries (§12). S7 must not change functionality, so the protocol's methods, parameters, results and events stay the same **as data** (R8 compares `rpc.describe` like any other response, after parsing). Formatting and the version string are free. So most slices answer "IDE impact: none on the wire". Each still records the six answers of §2.2; no IDE is built or run (OD-31). What the rewrite changes for the IDE is the engine's *form*: a native binary, no Node, start-up time, the testkit and CI. That is queued as RQ-39…RQ-48. Wire changes made later by S3–S6 queue their own RQ entries, as written in their items.

#### S7 architecture (settled; details in decision NNNN-rust-architecture)

**Workspace (OD-20).**
- During S7 there is **one engine Cargo workspace at the repository root**: `Cargo.toml` with `members = ["crates/*", "xtask"]` and `exclude = ["ide"]`. The IDE's workspace under `ide/` is **not touched in Stream S** (§6.1).
- The lead pass checked that the two workspaces coexist, and that the IDE can use an engine crate by path without being a member (spike `ws`: both build, two lockfiles).
- Stream I decides whether to make `ide/crates/*` members of the root workspace (one lockfile, one toolchain pin, one `deny.toml`). That is RQ-48, recommended.
- The toolchain pin is the IDE's (`1.100.1`, `rust-toolchain.toml` at the root as well). Both pins move together.

**Crates.** The direction is strictly downward; a `cargo metadata` test refuses upward edges. The TypeScript `src/core` has import cycles between almost every pair of folders, so there is **one `sherpa-engine` crate** whose modules mirror `src/core` folders one to one (file-by-file review), not one crate per slice. Three edges are inverted with traits so that the lower crates are acyclic: `ir/checks` moves up into the engine; `model/runner → eval` becomes a `RoleGate` trait; `ir/provenance → spec/decisions` takes a loader. Slices are units of work, not crate boundaries.

| Crate | Owns (TypeScript origin) |
|---|---|
| `sherpa-js` | limited to what hashes and fixed engine texts need: f64 numbers (ints above 2^53 lose precision as in JS), `toFixed`/`Math.round` for numbers rendered into texts and prompts, canonical JSON and `hashOf` **identical to the oracle's** (JS key order, ECMAScript numbers, UTF-16 sort; OD-31), UTF-16 lengths and offsets (token estimates, diagnostic ranges, redaction offsets), an ECMAScript regex adapter (`regress`). No `JSON.stringify` formatting parity (OD-30) |
| `sherpa-yaml` | parse with UTF-16 line/column ranges and `uniqueKeys` (`saphyr-parser`); a deterministic, readable emitter of sherpa's own (OD-30: no eemeli compatibility); a comment-preserving editor for `ir/operations.apply` and the settings edit (`yaml-edit` lossless CST or an own re-render; deterministic) |
| `sherpa-schema` | JSON Schema 2020-12 (`jsonschema`, no default features), with ajv-compatible diagnostics |
| `sherpa-cel` | facade over a **vendored** `cel-core` (`crates/vendor/cel-core`): IR types → declarations, wire forms, strictness rules |
| `sherpa-signing`, `sherpa-exec` | `ssh-keygen` wrapper and acts; every subprocess (process groups, timeouts, cancellation, env scrub) |
| `sherpa-ir`, `sherpa-interp` | IR kernel (workspace, paths, links, versions, operation log); interpreter, walks, vectors, oracle |
| `sherpa-model` | runner, cache keys, budgets, recordings, redaction, providers (`claude-code`, `anthropic`, `openai-compatible`, scripted) |
| `sherpa-engine` | everything else in `core/`, including `api` (the use cases as functions taking a `Ctx`) |
| `sherpa-protocol` (+ `-macros`) | the method table declared once: wire types, flags, events, errors, exits; produces `rpc.describe`, the CLI grammar and the generated sections of `docs/protocol.md` (OD-21) |
| `sherpa-server`, `sherpa-cli` | stdio and WebSocket server, write queue, cancellation, events, watcher; the `sherpa` binary |
| `sherpa-test-support` | port of `test/support/` (named so as not to clash with the IDE's `sherpa-testkit`) |
| `sherpa-diff` (dev only) | the differential harness (S7-H); deleted at cutover except its regression cases |
| `xtask` | `protocol`, `ir-reference`, `parity`, `diff`, `judges`, `cel-conformance`, `ci` (the CI steps, runnable locally because the session never pushes) |

**Libraries and semantics.**

| Need | Choice | Evidence | Why not the alternative |
|---|---|---|---|
| JSON hashes and numbers | `serde_json` (`preserve_order`) + `indexmap` + `ryu-js`; canonical JSON for `hashOf` **identical to the oracle's** (OD-31): JS key order (array-index keys first), ECMAScript number formatting, UTF-16 key sorting, the same escapes | 137/137 repository files and 21/21 edge cases identical (spike A). This is determinism, not compatibility: unit keys, lock body and input hashes, packet and approval hashes stay valid across the cutover | — |
| YAML parse | `saphyr-parser` 0.4 + own `uniqueKeys`, error codes, UTF-16 columns | the parsed data of every repository file equals Node's (spike A) | — |
| YAML emit | **any deterministic, readable emitter** (sherpa's own over `saphyr`, or `saphyr`'s emitter with sherpa's quoting rules). The differential compares written YAML **after parsing** (OD-30) | both proposals' prototypes reached 49/49 sample files byte for byte, which is no longer needed | an eemeli-compatible port (dropped by OD-30) |
| IR edits (operation log) | a deterministic, comment-preserving edit of the IR YAML (`set`/`delete` by path), designed for Rust. Replay re-executes operations and compares with **the same engine's** recorded `to` hashes. Operation logs written by the TypeScript engine are not replayed by Rust (OD-30): the sample has none (`examples/notes/.sherpa/ir/operations/` does not exist), and fixtures that have some are regenerated | — | porting eemeli's Document model (dropped by OD-30) |
| CEL | **vendored `cel-core` 0.5.1 for both check and evaluate** (one semantics, decision 0005), with two patches (insertion-ordered maps; `dyn` index-then-select in the checker), behind a strictness facade (refuse `int == double` and `has()` on map literals, as cel-js does; entities as message types with field types). `cel` 0.16 is a dev-dependency only, as a second evaluation oracle in tests | check verdicts 137/137 (architecture spike B2). **Lead pass:** `cel-core`'s evaluator gave **11,518/11,518** identical results on every evaluation the TS engine made on the sample, once its checker was bypassed for 36 evaluations of `notes[0].id`-style expressions that it wrongly refuses when `notes` is `dyn` ("undefined field 'id' on type 'V#140'"). Its maps print sorted (`{"z":1,"a":2}` → `a, z`) | `cel` 0.16 has no checker; writing a CEL implementation from scratch is the fallback only if the R2 stop finds the facade cannot reach parity |
| Regexes | `regress` (ECMAScript) for **every pattern that comes from data**: CEL `matches` (with the same `\s` → Unicode White_Space rewrite as `cel.ts`), pack `read.problems`, settings, release, G3 API patterns. `regex` only for fixed engine patterns. The few fixed lookbehind patterns (`ir/rename.ts:50`, `ir/checks.ts:980,989`) are rewritten as code or use `regress` | pack pattern `(?=\[)` refused by `regex`, accepted by `regress` (spike G) | an RE2 tightening would refuse IRs the TS engine accepts: a behaviour change, not allowed in S7 |
| Order | **deterministic code-point order** (UTF-8 byte order) for every sort whose result is observable; no locale collation. R0-07 makes the TypeScript oracle use the same order, so that ordered lists compare equal as data | ICU order differs from code-point order at 7/48 keys of the sample's iOS lock (spike F) | ICU4X (dropped: no reason to keep ICU semantics) |
| SSH | keep `ssh-keygen -Y` as a subprocess for sign **and** verify during S7 (the exec log proves equal argv). In-process verify with `ssh-key` 0.7 (interoperable both ways, spike E) comes after the cutover | — | parity first |
| Processes, async | `tokio` (process groups, `kill_on_drop`, SIGTERM then SIGKILL), `tokio-util` cancellation. The core stays synchronous like the TS core; the server runs calls on the blocking pool | — | — |
| Network | `reqwest` (rustls) for `anthropic`/`openai-compatible` and the Gradle download; SSE by hand; `tokio-tungstenite` for WebSocket | — | no maintained Anthropic Rust SDK |
| CLI | `clap` builder, generated from the method table's CLI strings. **Usage and help texts are rendered by sherpa's own code from the table**; they are compared as text, since they are what a person reads | — | — |
| IDs | `uuid` (v7, OD-24) with an injected clock and the **portable seeded generator defined in R0-04**, so test runs are deterministic under `SHERPA_SEED` (IDs exist only in Rust, from S6-08) | — | — |
| Assets | `schemas/`, `prompts/`, `packs/`, `profiles/`, `evals/` embedded; `examples/notes` embedded as a compressed archive for G0 (OD-23) | — | — |
| Tests | `cargo-nextest`, `insta` (texts that are not project files), `proptest`, `fail` (failpoints for kill-mid-step), `tempfile` | — | — |

**Corrections to the proposals found by the lead pass:**
- The ULID bucket of a 6-character code is 2^20 ms ≈ **17.5 minutes**, not 4.4 minutes (N-9). This no longer matters: GUIDs (OD-24).
- **Removed by OD-30:** the eemeli emitter port, the Document-model port, JS number formatting and key-order parity in files, ICU collation, the settings `lineWidth` question, the operation-log epoch.

#### R0: the TypeScript pre-wave (on `sherpa/followup`, before the tag)

R0 follows the Stream S template. Every item is test-driven, has an IDE impact check, and gets a decision where needed. **None changes what a person sees in a flow.** Each one does one of three things: makes the engine deterministic under test, makes it observable from outside, or removes code so that it need not be ported. R0 ends with the tag **`ts-oracle`** (local, never pushed) and the report `docs/followup/reports/S7-R0.md` (no stop).

##### S7-R0-01 Call capture
- **Traces:** migration proposal §3 R0-1; architecture risk R4 (prompt drift is invisible to G0).
- **Problem:** run logs keep only `promptHash`. A port that builds a prompt one byte differently would pass every test that uses recordings by label.
- **Fix:** `SHERPA_CALL_LOG=<file>` appends one canonical-JSON line per `ProviderCall` made by the runner (`model/runner.ts`): label, role, model, effort, `maxTokens`, system texts, messages, tools and output schema. This works with or without a recording. It stays after the cutover, as a debugging and IDE facility.
- **Acceptance:** a test runs a scripted flow with the log on and asserts that the lines are the exact calls (and that nothing is logged when the variable is off).
- **IDE impact:** none (an environment variable). **Depends on:** none. **Decision:** NNNN-oracle-hooks.

##### S7-R0-02 Tool recordings for a spawned engine
- **Traces:** migration proposal R0-2; IDE follow-up **F-10**; IDE decision 0004.
- **Problem:** stand-in Xcode and Gradle exist only in process (`session.exec`), so a spawned `sherpa serve` cannot reach G3, G4 or G5 without real tools.
- **Fix:** `SHERPA_TOOLS=<file>`. It is accepted only with a recording or scripted provider, as `--now` is. `realExec` then answers from a scripted table (program and argv pattern → exit code, output, files to write) and appends every exec (program, argv, cwd relative to the root, environment delta, timeout) to a log.
- **Acceptance:** the sample's G3 and G4 run to a verdict under `sherpa serve` with a tools file and no Xcode or Gradle; the refusal test with a real provider.
- **IDE impact:** yes: RQ-43 (live flows to `done`; supersedes IDE decision 0004's FakeEngine-only proofs). **Depends on:** none. **Decision:** NNNN-oracle-hooks.

##### S7-R0-03 Served-answer export ("test lifting")
- **Traces:** migration proposal R0-3, §6.3.
- **Fix:** `SHERPA_RECORD_SERVED=<file>`: the scripted provider and the tool stand-ins write every answer they served as a static recording, including answers a test computes in a callback (e.g. `writtenFrom(call)`). Both engines can then replay a TypeScript test's answers. This is a test device, deleted at cutover.
- **Acceptance:** one in-process test re-run from its exported recording through the CLI gives the same files.
- **IDE impact:** none.

##### S7-R0-04 Seeded IDs and randomness
- **Traces:** migration proposal R0-4; S6-08.
- **Fix:** `SHERPA_SEED=<n>` (same guard as `--now`) seeds every random value of the engine (temporary names, any random choice), except the WebSocket token, which is given with `--token`. The generator is a **portable algorithm written into the decision** (e.g. SplitMix64), not Node's `randomBytes`, so the Rust engine can reproduce it bit for bit. At `ts-oracle` record IDs are still `CH-n`/`D-nnn`. S6-08's GUIDs (UUIDv7, OD-24) are written later in Rust, and they draw their random bits from the same seeded generator under `SHERPA_SEED` (OD-29).
- **Acceptance:** two runs with one seed give identical trees; a different seed gives different IDs.
- **IDE impact:** none.

##### S7-R0-05 Engine-owned messages
- **Traces:** migration proposal R0-5, risk K1/K8.
- **Problem:** several messages a person (and a prompt) sees come from libraries or from Node, and no Rust library can produce them:
  - cel-js's first error line (`cel.ts:59-61`);
  - ajv fallbacks (`validate.ts:53`);
  - eemeli codes (`document.ts:22-28`);
  - `JSON.parse` and `fs` errors (`ENOENT: …`);
  - child-process errors.

  These texts reach committed findings and the reviser's prompt (`reviser.ts:143,259`).
- **Fix:** every such text becomes an engine text, with a stable rule ID. The OS `errno` text of a failed spawn keeps a fixed engine prefix (N7).
- **Acceptance:** a test per source asserts the engine wording; no message contains a library's text (grep test over the message tables).
- **IDE impact:** the texts of some refusals change (same codes and rules): queue RQ-47 only if an IDE test matches a library text.

##### S7-R0-06 The probe
- **Traces:** migration proposal R0-6, §5.4.
- **Fix:** a hidden `sherpa __probe` command reads JSON lines on stdin and answers JSON lines. It covers: `yaml.parse` (data, ranges, diagnostics), `yaml.stringify`, `yaml.document.set/delete`, `json.canonical`, `hash`, `cel.check`, `cel.eval`, `schema.validate`, `ir.check`, `link`, `interpreter.run`, `walks`, `mutants`, `template.render`, `plan.units`, `diff.unified`, `redact.leaks`, `packet.lint`, `tokens.estimate`, `settings.resolve`. It is deleted at cutover in both engines.
- **Acceptance:** each verb has a test; throughput is measured and reported (it sizes S7-H's PR suites).
- **IDE impact:** none.

##### S7-R0-07 Deterministic order (reduced by OD-30)
- **Traces:** migration proposal R0-7; architecture spike F; OD-28 as amended by OD-30.
- **Evidence:** 19 `localeCompare` sites, including `plan.ts:121,604`, `questions.ts:235`, `ide.ts:110`, `library.ts:69,109,254` and `generate/write.ts:96`.
- **Fix:** replace them with code-point order in TypeScript, before the tag. This makes the oracle's ordered results (inbox, gate rows, unit order) comparable with Rust's as data. It is not about file bytes: the sample's lock files may reorder, and they are rewritten by the Rust engine at R9 anyway.
- **Acceptance:** a test with mixed-case and punctuated keys asserts the order; the sample's `drift`, `ir replay` and replay stay green.
- **IDE impact:** list orders in some results: queue RQ-47 if an IDE test asserts an order.

##### S7-R0-08 Pack scripts without Node: moved to S5-08, in Rust (OD-22, OD-29)
- **Traces:** migration proposal R0-8; architecture proposal §4.11; N-8.
- **Status:** **not done in R0.** `sherpa pack-tool`, the `{sherpa}` placeholder in `pack.yaml`, and the change of the sample's packs are written **in Rust in S5-08**, with the packs 0.4.0 bump: one bump, one G0 re-accept, on the Rust engine. Step (b) of the Node removal happens there.
- **Evidence (verified by the lead pass):**
  - packs run **12 `.mjs` scripts (488 lines)** through `{node}`, which is `process.execPath` (`generate/adapter.ts:62-64`). That is 11 command lines in each `pack.yaml` (`packs/ios/pack.yaml:222-285`, `packs/android/pack.yaml:231-293`);
  - **each project keeps its own copy of the packs** (`.sherpa/packs/<target>/`, `api.ts:575-582`), and `examples/notes/.sherpa/packs/*` holds the same 12 scripts.
- **Consequence for S7:** the Rust engine keeps the `{node}` placeholder until S5-08. In Rust, `{node}` means the `node` program found on the engine's `PATH` (or `SHERPA_NODE`). If none is found, a pack command that names `{node}` fails with exit 1 and an engine message ("this pack command runs a Node script; install Node 22 or later, until packs 0.4.0"). The differential normalises the Node path as `<NODE>` (N1). The exec log must otherwise be equal.

##### S7-R0-09 Remove what must not be ported (done in S2, OD-25 move 3, OD-30)
- **Traces:** migration proposal R0-9, §8.4; architecture proposal §7.
- **Status:** done in S2 (S2-01's S7 note); no alias is kept (OD-30). R0 only checks the list at the tagged tree: it re-runs `knip`, and removes any dead export S0–S2 left, plus `lock migrate` if no format-1 lock exists.
- **Fix (as done in S2):** with the owner's confirmation, remove:
  - the 21 deprecated `change.*` aliases and `sherpa change …` (0171), and `tools.gradle`;
  - whatever S1–S2 left obsolete: `approvals.ratify`, the role parts of `approvers.*`, `e1.table`, `scripts/change.ts`, `scripts/e1.ts`, and `lock migrate` if no format-1 lock exists outside history;
  - dead exports, found with `knip` at the tagged tree. The proposal's grep list is a lower bound: `DELIVERIES`, `briefExists`, `changeRoot`, `changedLines`, `diffOf`, `existsApprovers`, `gateUnits`, `hasTranscript`, `inForce`, `interviewExists`, `walkVectors`.

  A thing that is not ported must already be absent from the oracle, or `rpc.describe` and `docs/protocol.md` would differ.
- **Acceptance:** protocol regenerated; suite green; the removal list in the report.
- **IDE impact:** removed methods: the IDE binds none of them after Stream I (it is aligned to the protocol as at S6 exit, OD-30); check `ide/crates/sherpa-protocol/src/methods.rs` and note any in RQ-45.

##### S7-R0-10 A real engine version: moved to S6-10, in Rust (OD-25 move 4, OD-29)
- **Traces:** IDE follow-up **F-11**.
- **Status:** not done in TypeScript. The oracle answers `engine.version` `0.0.0`, which the differential normalises (N5). In S6-10 the Rust engine gets `sherpa --version` and `engine.version` = `<semver> (<commit>)`, first release `1.0.0` (decision NNNN-engine-version).
- **IDE impact:** RQ-42, produced by S6-10.

##### S7-R0-11 The engine's own path
- **Traces:** migration proposal R0-11; `api.ts:632`; `adapter.ts:64`.
- **Fix:** one value, `{sherpa}`, means the running engine. It is the command line that starts it: in TypeScript `[execPath, …execArgv, argv[1]]`, spliced into argv; in Rust `current_exe()`. In R0 it is used by `hook install`; from S5-08 the packs use it too (`{sherpa} pack-tool`). The hook already prefers a `sherpa` on `PATH`; old hooks that fall back to a Node path keep working until Node is removed, and the R9 docs tell people to re-run `sherpa hook install`.
- **Acceptance:** hook tests assert the shape (paths normalised by N1).
- **IDE impact:** none.

##### S7-R0-12 G0 sees prompt assembly: moved to S7-R6, in Rust (OD-30)
- **Traces:** architecture risk R4.
- **Status:** not done in TypeScript. Prompts may differ in embedded formatting between engines, so G0 has to be accepted again on the Rust engine whatever happens. The `assembly` fingerprint group (an engine constant bumped by any change to prompt-assembly code, with a test that fails when a prompt-building file changes without the bump) is written in Rust at R6. G0 is accepted on the Rust engine at S3-01, which needs an accepted G0 anyway. This saves the TypeScript re-accept.

##### S7-R0-13 Determinism inventory
- **Traces:** migration risks K16, K19; architecture corrections above.
- **Fix:**
  1. List every module-level mutable that makes a result depend on history: the known-secrets set `model/redact.ts:56`, the prompt cache `prompts.ts:5`, the hand-record cache and signature memo `hand/record.ts:96,133`, compiled schemas `ir/validate.ts:15`. For each, record its scope (per process, per server lifetime). The Rust engine keeps the same scope, or a `BUG-nn` entry records the difference.
  2. Remove every remaining real-clock read outside the injected clock (N3).
- **Acceptance:** the inventory in the report; `grep` tests for clock reads.
- **IDE impact:** none.

**R0 exit:** R0-01…R0-07, R0-11 and R0-13 done (R0-08 is in S5-08, R0-09 was done in S2, R0-10 is in S6-10, R0-12 is in R6); suite, sample checks and clean-clone replay green on macOS; tag `ts-oracle`; R0 report.

#### S7-H The differential harness (`sherpa-diff`)
- **Traces:** migration proposal §5; architecture proposal §10.
- **Problem:** 28–30k lines cannot be proven equal at the end in one go, and the TypeScript tests import internals that the Rust design restructures.
- **Fix:** a dev-only crate `sherpa-diff` (`cargo xtask diff`). It runs the **oracle** and the **candidate** on identical sandbox copies and compares **behaviour** (OD-30):
  - the oracle is `node` on a worktree of `ts-oracle` in `target/oracle/`, `npm ci && npm run build` once, cached by lockfile hash and tag;
  - the candidate is `target/{debug,release}/sherpa`.

  Engines are a trait: `Oracle` and `Candidate`. Mixed chains, where engines alternate on one project, are dropped: OD-30 needs no engine to read what the other wrote. The pieces are:
  - **Cases** are data (`diff/cases/**/*.yaml`: setup, environment, steps) plus seeded generators. A failing case is shrunk and kept in `diff/regressions/`.
  - **Observations compared:**
    - exit codes; stdout and stderr (JSON output as parsed data; human text as text);
    - the **set** of files written under the root and `SHERPA_HOME` (paths, presence or absence, mode);
    - their content: YAML and JSON **as parsed data**; other text as text, where the text is what a person or a tool reads (generated code from templates, Markdown views, packet text, CLI texts);
    - the call log (R0-01): prompt **content**, with embedded YAML/JSON blocks compared as parsed data (N13);
    - the exec log (R0-02): program, argv, cwd, env delta;
    - every RPC response and the events of each call, in order, as parsed JSON.

    Formatting is never compared: whitespace, key order inside objects, quoting and number spelling in YAML/JSON. Byte identity of files is checked only **within one engine's run**, where its behaviour depends on bytes. **Canonical hashes are compared across engines by value** (OD-31, see N11).
  - **Normalisation catalogue N1–N13** (`diff/normalise.toml`). Each rule applies only to the observations it names. A new rule needs the owner's review in a stop report; anything not listed must match exactly (after parsing, for YAML/JSON):

| # | Source | Rule | Scope |
|---|---|---|---|
| N1 | absolute paths: root, `SHERPA_HOME`, `TMPDIR`, the engine repository (`{pack}`), the binary (`{sherpa}`), the Node program behind `{node}` (until S5-08) | `<ROOT>`, `<HOME>`, `<TMP>`, `<REPO>`, `<SHERPA>`, `<NODE>` | text observations and JSONL; never inside hashed content |
| N2 | wall-clock durations (`latencyMs`, `ms`, elapsed fields; `performance.now` `api.ts:290`; `Date.now` `backport/code.ts:62`) | value → `0` for the listed keys only | run logs, `progress` events, named `metrics` fields |
| N3 | dates | none: every clock is injected (`--now`); a real-clock read is a bug fixed in R0-13 | — |
| N4 | PID, host, start time in `.sherpa/.lock` | `<PID>`, `<HOST>`, `<T>` | the lock file only |
| N5 | engine identity (`engine.version`, `--version`) | `<VERSION>` | hello, describe, `--version` |
| N6 | call IDs `c<n>` | none: deterministic per connection | — |
| N7 | host error texts R0-05 cannot own (OS `errno` of a failed spawn) | `<HOST-ERROR>` after the engine's fixed prefix | stderr and error messages |
| N8 | interleaving of concurrent calls | compare per call, not across calls | concurrency scripts only |
| N9 | mtimes, inodes, directory listing order; **formatting of YAML/JSON** (whitespace, object key order, quoting, number spelling) | not observed: files are compared as a sorted tree, and YAML/JSON after parsing | all file and response observations |
| N10 | GUIDs (UUIDv7) and random values | none with `SHERPA_SEED` (R0-04); otherwise alpha-renaming by first appearance | owner shadow runs only |
| N11 | `ssh-keygen` key material and signatures | the signature verifies in both and binds the same packet hash; key bytes not compared | `signing: ssh` cases |

  **Hash values are compared by value (OD-31):** `sha256:` strings, content-addressed names (`packets/<hash>.md`), unit keys, lock body and input hashes, packet and approval hashes must be identical between the engines.
| N12 | WebSocket token | given with `--token` | — |
| N13 | YAML/JSON embedded in prompts and texts (e.g. the reviser's quoted findings, `reviser.ts:143,259`) | parsed and compared as data inside the call log; the surrounding text must match exactly | call log, packet text |

  - **Not normalised** (they are behaviour): every canonical hash (OD-31), token estimates (UTF-16 length / 4), costs, mutation scores (as numbers), every order of an ordered list, every message text, numbers rendered into texts and prompts (`toFixed`).
  - **Corpora:**
    - C1: the sample (every read, `--plan`, `drift`, `replay`, `ir replay`, views, RPC reads; ~150 cases);
    - C2: every fixture of `test/` and `evals/cases/`;
    - C3: lifted tests (R0-03; ~60–70 % of the TypeScript tests);
    - C4: ~40 flow scripts to `done` (flows A and B, park, close, resume, rebase, worktree, cancel, green light, failure after it) with recordings, tool recordings, `--now` and a seed. A script feeds each engine only what that engine wrote itself;
    - C5: ≥ 20k schema-aware IR mutants;
    - C6: 50 synthetic projects (the S0-07 builder);
    - C7: probe property suites at 10⁴ per PR and 10⁶ nightly (YAML parse as data and ranges; Rust's own YAML write→parse round trip; **typed** CEL expressions × values; interpreter scenarios; templates; unified diffs; redaction);
    - C8: the IDE's recorded session files (`ide/fixtures/` traffic) replayed as RPC scripts by the harness. They are read as data; no IDE code is built (OD-31);
    - C9: regressions.
  - **Oracle self-check:** each case runs twice on the oracle. A difference after normalisation is hidden nondeterminism, fixed in R0 (new tag `ts-oracle-2` by decision) or catalogued with the owner's review; it is never ignored.
  - **Owner shadow mode:** `cargo xtask diff --shadow` on the owner's Mac runs G3, G4 and a G5 dry run with **real Xcode and Gradle**, the sample's recording (no model) and twin copies. It runs at R5 and at R8.
  - **Bug-for-bug:** a defect found in the oracle after the tag becomes `BUG-nn` in `diff/bugs.md` (what, where, a failing case) and is reproduced in Rust. It is fixed after the cutover, in Rust, as an ordinary item. The exceptions are security, data-loss and oracle-nondeterminism defects: those are fixed in both engines with a new tag, by decision.
  - **Equivalence from R4 (OD-32, 2026-12-16):** from S7-R4 on, a difference counts only if it is in a CLI or RPC result or event, an exit code, a rule ID, a record or hash (as data), a stored oracle, or behaviour on a valid project. The wording of an error on malformed input, and which of two errors on one broken file is reported first, may differ: each such case is catalogued (`diff/normalise.toml` or the slice report) instead of reproduced. A generated corpus whose worlds mostly fail `ir check` is judged on rule IDs and exit codes, not on JavaScript's error texts. R4–R8 may be structured as idiomatic Rust; the TypeScript tests stay the spec. R1–R3 keep their strict proof.
  - **Workspace skeleton and CI jobs** (S7 CI) are created here.
- **Acceptance:** the oracle against itself gives **zero** diffs on C1–C4 after parsing and normalisation; the empty Rust binary gives the expected diffs; the catalogue reviewed in decision NNNN-differential-harness; probe throughput measured.
- **IDE impact:** none (dev tooling). It runs the §2.2 check anyway (all "no").
- **Depends on:** R0 (`ts-oracle`). **Decision:** NNNN-rust-rewrite-strategy (vertical slices + differential; production strangler and NAPI refused), NNNN-differential-harness, NNNN-bug-for-bug.

#### The slices

Each slice ports the TypeScript listed and makes a set of commands comparable. It moves the TypeScript tests listed (§ test porting) and ends with a report `docs/followup/reports/S7-R<n>.md`, which has the nine sections of §0.5 with "Audit tests" renamed "Differential and parity ledger". Commits are one per coherent step, with the slice ID in the subject (e.g. `S7-R2-03: CEL facade strictness`), on `sherpa/rust`. **IDE impact** is checked at the end of every slice (§2.2) and recorded as in every Stream S item.

##### S7-R1 Foundations
- **Ports:** `util.ts` (canonical JSON, `sha256:`), `diagnostics.ts`, `store.ts` (atomic writes, process lock of S1-04), `ir/document.ts` (YAML parse with ranges), the UTF-16 and regex modules, `settings.ts`, `signing.ts` (subprocess), `prompts.ts`, the CLI skeleton (argument grammar, usage texts, exits 0–5, `--json`). Crates: `sherpa-js`, `sherpa-yaml` (parse and emit), `sherpa-exec`, `sherpa-signing`.
- **Comparable:** probes `yaml.parse`, `yaml.stringify`, `json.canonical`, `hash`, `tokens.estimate`, `settings.resolve`; CLI `--help`, `--version`, usage errors.
- **Tests moved:** `profile.test.ts`, the YAML parts of `validate.test.ts`, the quote and redact parts of `model.test.ts`, parts of `settings.test.ts`.
- **Acceptance:**
  - the parser gives identical data **and ranges** (diagnostic positions) on every corpus file and on 10⁵ fuzzed documents;
  - Rust's emitter: write → parse gives the same data on 10⁶ generated values;
  - canonical JSON and `hashOf` identical to the oracle's on every corpus file and on 10⁶ generated values (floats, `-0`, ints above 2^53, astral and index-like keys) (OD-31);
  - CLI usage texts are identical as text.
- **IDE impact:** none on the wire (check run; expected "none"). **Depends on:** S7-H. **Decision:** NNNN-js-semantics, NNNN-yaml-compatibility.

##### S7-R2 IR static (owner stop: CEL and interpreter go/no-go)
- **Ports:** `ir/validate.ts` (with ajv-compatible diagnostics), `cel/*` (facade over the vendored `cel-core`), `ir/types.ts`, `scopes.ts`, `checks.ts` (deterministic layers), `link.ts`, `link-write.ts`, `version.ts`, `operations.ts` (operation log and replay, on Rust's own comment-preserving editor), `provenance.ts`, `rename.ts`, `workspace.ts`, `library.ts`, `app.ts`, `targets.ts`, `assets/*`. The settings edit (`settings.ts:338-340`) uses the same editor. Crates: `sherpa-schema`, `sherpa-cel`, `sherpa-ir`.
- **Comparable:** `ir check`, `ir replay`, `ir refs`, `ir graph`, `ir show`, the read parts of `status`; probes `schema.validate`, `cel.check`, `cel.eval`, `ir.check`, `link`, `yaml.document.*`.
- **Tests moved:** `checks.test.ts`, the CEL and linker parts of `core.test.ts`, `validate.test.ts`, the version parts of `freeze.test.ts`, `operations.test.ts`, `hooks.test.ts`.
- **Acceptance:** 0 diffs on:
  - the sample and all fixtures;
  - the C5 mutation corpus (≥ 20k);
  - the CEL property suite (≥ 10⁵ typed expressions × values, plus every expression in the sample, packs and fixtures; `cel` 0.16 as a second oracle on evaluation);
  - the cel-spec conformance subset the IR uses (`cargo xtask cel-conformance`, from `docs/m0/cel-conformance/`, reporting deltas);
  - **IR edits:** every IR of the repository and fixtures × 10⁴ random `set`/`delete` paths: the result parses to the same data as the oracle's, comments are kept, and Rust's own replay reproduces Rust's own `to` hashes;
  - diagnostics lists identical as data on C5 (rule, path, message). If `jsonschema` cannot be made to emit ajv's error set (27 of 600 differed after the cascade filter), an own validator for the schema subset sherpa uses replaces it.

  S0-07's benchmark and S6-07's target ("repeated check < 10 % of the first") are measured here on the Rust checks. S6-07, written in Rust later, uses this measurement to decide whether a cache is needed (OD-25 move 1).
- **Stop for the owner: go/no-go** for the rest of the rewrite. R2 now checks two things:
  1. **CEL type checking and evaluation semantics** (the facade over `cel-core`: verdicts, results, errors as engine texts) on the corpora above;
  2. **the interpreter producing the same vectors and walks as data**, measured early with an R3 spike on the sample's four IRs.

  YAML is no longer a go/no-go item (OD-30). If the rewrite stops, the proposed default applies (see "Stops"): S3–S6 resume in TypeScript from `ts-oracle`.
- **IDE impact:** none on the wire. Diagnostics texts are unchanged by construction. **Depends on:** R1. **Decision:** NNNN-cel-profile (vendored `cel-core`, patches, strictness rules), NNNN-yaml (parser contract, deterministic emitter, IR editor).

##### S7-R3 Interpreter and projections
- **Ports:** `interpreter/*` (run, walks with mulberry32 from sha256 and `Math.imul` → `u32::wrapping_mul`, samples, mutate, oracle, views, vectors, defaults), `projections/*`, `ide.ts`. Crate: `sherpa-interp`.
- **Comparable:** `ir views`, scenario runs, `vectors.json` and `walks.json`, mutation scores, Markdown views, `ir.read`, `file.read`.
- **Tests moved:** the interpreter parts of `core.test.ts`, `walks.test.ts`, `views.test.ts`, `mutants.test.ts`, `projections.test.ts`.
- **Acceptance:**
  - **every stored `vectors.json` and `walks.json` in the repository and the fixtures is recomputed equal as data** (same vectors, same walks, same seeds; mulberry32 exact). G3/G4's `oracle/edited` compares a stored file with what **the same engine** computes, so at R9 the Rust engine rewrites these files and its own check then holds;
  - the interpreter property suite has 0 diffs;
  - mutation scores are equal as numbers.
- **IDE impact:** none on the wire. **Depends on:** R2.

##### S7-R4 Deterministic generation
- **Ports:** `generate/*` (plan, template language verbatim, write, lock, drift, static, view, adapter, cold, tools pinning and download), `replay.ts`. The adapter keeps the `{node}` placeholder of the packs until S5-08 (`node` on the engine's `PATH`, or `SHERPA_NODE`; see R0-08).
- **Comparable:** `drift`, `generate --plan`, `replay` (D1), template rendering of both packs, `sherpa.lock.json`.
- **Tests moved:** `generate.test.ts`, `lock.test.ts`, `replay.test.ts`, `tools.test.ts`, the plan parts of `walks.test.ts`, `cold-proof.test.ts`.
- **Acceptance:**
  - every template-rendered generated file is identical as text (it is what the compiler reads), apart from its header line;
  - the generation plan (units, kinds, paths, order) is identical as data;
  - the lock file is equal as data, **hashes included** (unit keys, body hashes; OD-31);
  - on `examples/notes` as committed, with no re-lock, the Rust binary's `drift`, `replay` and `ir replay` exit 0 on a clean clone;
  - replay of D1 behaves the same on the 50 synthetic projects;
  - pack commands that name `{node}` produce the same exec log as the oracle, with the Node path normalised (N1); a missing `node` gives the engine message of R0-08.
- **IDE impact:** none on the wire. **Depends on:** R3.

##### S7-R5 Gates, packets, policy (owner stop)
- **Ports:** `gates/*` (program layers of G1–G5, freeze, findings, the green light and the program verdicts of S2, hooks, risk), `packets/*`, `policy.ts`, `questions.ts`, `answers.ts`, `metrics.ts`, `release.ts`.
- **Comparable:** every gate's deterministic layers; packet text and hash; the green-light packet; recorded acts (P-D) and the `signing: ssh` variant; `inbox`, `policy show`, `metrics`, release records; G3 and G4 with tool recordings.
- **Tests moved:** `gates`, `packets`, `policy`, `policy-g3`, `g3`, `g4`, `g5`, `signing`, `questions`, `answers`, `release`, `hooks-g3`, `guesses`, `unmeasured` and `ios-view-host` (`*.test.ts`), plus the S0–S2 tests of these areas. `ios-view-host` runs the real `declared.mjs` with `plutil`: in Rust it stays a macOS test that needs `node` on `PATH` until S5-08, when it switches to `pack-tool declared`.
- **Acceptance:** every **no-model** CLI command and RPC read at parity on C1–C6 (as data); packet **text and hashes** identical (OD-31), so acts recorded by the oracle are valid for Rust; one clean **owner shadow run** with real tools. **Stop for the owner.**
- **IDE impact:** none on the wire. **Depends on:** R4.

##### S7-R6 Model layer and G0
- **Ports:** `model/*` (runner, cache keys, run logs, budgets, redaction with UTF-16 offsets, recordings, `claude-code` subprocess, `anthropic` over `reqwest` with the SDK's retry policy, `openai-compatible`), `eval/*` (fingerprint over embedded assets, canary, kinds), the G0 sample archive (OD-23), and the `assembly` fingerprint group (R0-12, now Rust only). Crate: `sherpa-model`.
- **Comparable:** the call log of every model-driven step with recordings (N13 for embedded YAML/JSON); recordings are looked up by label, as today; `eval --check`, `eval --blocked`; the `claude -p` argv and stdin through a **fake `claude` on `PATH`** (never the real CLI); HTTP providers against a local mock server.
- **Tests moved:** `model`, `providers`, `openai-compatible`, `eval`, `g0-groups`, `kinds` (`*.test.ts`).
- **Acceptance:**
  - identical call logs as content (the **prompt-assembly differential**, N13) and run logs as data (after N2) for every recorded flow and **every G0 case**;
  - identical request bodies (as JSON data) and headers (minus `user-agent`) on the mock server;
  - G0 runs on the embedded sample; the fingerprint is stable within the Rust engine. It is not compared with the oracle's: G0 is accepted again on the Rust engine at S3-01.
- **IDE impact:** none. **Depends on:** R5. **Decision:** OD-23.

##### S7-R7 Spec side and flows
- **Ports:** `spec/*`, `change/*`, `backport/*`, `flow/*`, `hand/*`, `api.ts`.
- **Ports, harness and tooling that S3–S6 need** (OD-29: nothing in S3–S6 may assume a TypeScript file exists after R9):
  - `scripts/judges.ts` (the E0/M9 judge harness with S0-03's per-case records, `--layered`, held-out count-only) → `cargo xtask judges`. It is the harness of E1–E10 (S3–S5) and S0-03's acceptance.
  - `docs/m9/proposal/clarify.ts` (applies the 0165 clarifications to a **copy** by recorded operations; imports `src/core/api` and `ir/operations`) → `cargo xtask clarify-copy <copy> <file>`, for S3-01's copy. The historical `.ts` file stays under `docs/` as a document.
  - S0-15's copy-preparation script (answer or reopen `Q-1` on a copy) → `cargo xtask prepare-copy`.
  - S0-07's synthetic-project builder (+10/+25/+50 features, frozen copies with valid hashes) → `cargo xtask synth`. It is used by C6, S6's benchmarks and S5-07.
  - Any other `scripts/*.ts` that S0–S2 added is ported here, or retired with a reason in the R7 report.

  G0 itself (`sherpa eval`) is engine code, ported in R6. The external suite's own tools (`~/Projects/sherpa-blind/f/tools/check.ts`, `split.ts`) live outside the repository: see S5-01.
- **Comparable:** every flow entry to `done` with recordings and tool recordings: interview, brief, IR writer, reviser, scenarios, delta, flow A (intent, IR change, new feature, refactor intent of S1-18), flow B (token, backport, neutral), park, close, resume, worktree, the single green light, the transactional apply, failure after the green light.
- **Tests moved:** `flow`, `flows`, `change`, `backport`, `hand`, `reviser`, `writer`, `scenarios`, `delta`, `pilot`, `library` and `project` (`*.test.ts`); **the 11 audit tests** (`test/audit/correctness.test.ts`); the kill-mid-step suite of S1-00; S1-03's read-purity test; S2-01's one-approval-per-flow test.
- **Acceptance:**
  - 0 diffs on every lifted case and every C4 script;
  - the kill-mid-step suite green in Rust (failpoints at every model call and file write, plus a real SIGKILL of a child `sherpa` for the server path), with the same final states as Node;
  - the judges harness gives identical records on two fixture cases (scripted provider);
  - `clarify-copy`, `prepare-copy` and `synth` give copies equal as data to their TypeScript originals.
- **IDE impact:** none on the wire. **Depends on:** R6.

##### S7-R8 CLI and server (owner stop: go/no-go to delete the Node engine)
- **Ports:**
  - `cli/main.ts` (generated from the method table; human texts per method);
  - `server/rpc.ts` and `server/serve.ts` as they stand at `ts-oracle`: stdio and WebSocket with token, origin and loopback checks; the write queue with S1-04's process lock; per-call cancellation; events; the watcher tick, plus an optional FSEvents trigger that keeps the tick's semantics. S6-05's `seq`/`rpc.since`, backpressure and `flow` event are **not** in the oracle; they are written later in Rust (OD-29);
  - `server/protocol-doc.ts`, `scripts/protocol.ts` → `cargo xtask protocol`;
  - `scripts/schema-reference.ts` → `cargo xtask ir-reference`;
  - `scripts/replay.ts` → `sherpa replay` (already a command).

  Under OD-25, S0-08's acceptance ("a trivial call answers in < 200 ms during a long read; a cancel is acknowledged while a read runs") is met here, by the blocking-pool design.
- **Tests moved:** `cli`, `server`, `ide`, `protocol` and `docs` (`*.test.ts`); `ide-client.test.ts` becomes a C4 RPC script (the file and `scripts/ide-client.ts` are deleted at R9).
- **Acceptance:**
  - `rpc.describe` is equal as data (methods, parameters, flags, events, errors), except `engine.version`;
  - `docs/protocol.md` and `docs/ir-reference.md` regenerated by xtask have the same content (the same tables); their formatting may change, and the xtask `--check` then guards Rust's own output;
  - every RPC script has 0 diffs after parsing;
  - **no IDE gate** (OD-30, IDE last): the IDE is not run against either engine in S7. The IDE's recorded sessions (C8) are replayed as **RPC scripts by the harness**, engine against engine, and Stream I alone re-aligns the IDE;
  - **start-up measurement** (F-25, Q-9): hello and first-read timings of both engines on fresh copies of the sample, measured by the harness's RPC client (the IDE's `cargo xtask budget 3` runs in Stream I, RQ-41);
  - the parity ledger is complete;
  - the go/no-go list below is ready.

  **Stop for the owner.**
- **IDE impact:** **yes, form only:**
  - RQ-39: discovery without Node;
  - RQ-41: start-up budget, re-measured;
  - RQ-45: shared protocol crate (OD-21);
  - RQ-47: refusal texts, list order, idle CPU.

  The functionality of the wire is unchanged.
- **Depends on:** R7.

##### S7-R9 Cutover and cleanup: step (a), the Node engine (owner stop; go-ahead for S3)
- **Fix, in order:**
  1. The owner accepts the R8 go/no-go.
  2. Tag the last commit with Node as **`ts-final`** (local), as a reference point.
  3. Convert `diff/regressions/` into Rust integration tests.
  4. **Re-freeze the sample and fixtures where formatting changed (OD-30, OD-31)** with a throwaway `cargo xtask regen` (deleted after use):
     - rewrite only the engine-written files whose **formatting** differs from Rust's writers (YAML records, pretty JSON such as `vectors.json`/`walks.json` and lock files, views); their parsed content and every hash stay the same;
     - drop operation logs written by TypeScript.

     No unit is regenerated and no model unit changes: unit keys and body hashes are identical across engines (OD-31). Frozen IR files are not rewritten. Commit the result as one "rewrite formatting with the Rust engine" commit.
  5. Delete the rows of the inventory below marked **(a)** in **one commit** (`S7-R9: remove the TypeScript engine (NNNN)`). The rows marked **(b)** (the pack scripts and the last Node runtime need) stay until S5-08.
  6. Commit docs and CI separately.
  7. Re-run the full Rust suite, the sample checks on a clean clone and the generated-doc checks.
  8. Merge `sherpa/rust` into `sherpa/followup` locally.
  9. Write the S7 final report `docs/followup/reports/S7.md`. From here on, S3–S6 are written in Rust on `sherpa/followup`.
- **Acceptance:**
  - **Node-engine-free proof (step (a)):** on a macOS account where `node`, `npm` and `npx` are not on `PATH`:
    - `cargo xtask ci` passes, except the tests tagged `needs-node` (the ones that run a pack's `.mjs` script on real tools; macOS only), which are skipped with a printed reason;
    - the sample checks pass;

    The commands that run pack scripts on real tools (G5 release checks, library builds, `sherpa run`) still need `node` until S5-08, and their message says so;
  - `git grep -nE 'npm|npx|tsx|vitest|node_modules|process\.execPath'` (the `{node}` lines of `pack.yaml` and `docs/packs.md` excepted until S5-08) outside `docs/m*/`, `docs/decisions/`, `docs/followup/audit/`, `docs/followup/reports/` and `docs/ide/reports/` (history) is empty;
  - the macOS CI job is green when the owner pushes.

  **Stop for the owner**, who gives the go-ahead for S3 on the Rust engine. The merge (OD-17) comes after S6.
- **IDE impact:** yes:
  - RQ-40: bundle the engine (F-26);
  - RQ-44: IDE CI without Node;
  - RQ-46: docs and install;
  - RQ-48: the IDE depends on the engine crates (OD-20).
- **Depends on:** R8 and the owner's go-ahead. **Decision:** NNNN-node-removal (the go/no-go and its evidence), NNNN-engine-distribution.

#### Test porting and the parity metric

- **Inventory at `ts-oracle`.** It is regenerated from `npx vitest run --reporter=json`. The lead pass's count on today's `develop` was 56 files, 616 tests, of which 611 pass, 4 fail for environment reasons and 1 is skipped (62.7 min with one worker). It will be about 680 at `ts-oracle` (after S2 and R0). The list includes the **11 audit tests** (`test/audit/correctness.test.ts`, S0-02, green since S1) and **every S0–S2 and R0 test**: the kill-mid-step tests (S1-00), read purity (S1-03), one approval per flow (S2-01), the S0-07 benchmark, the refactor intent (S1-18), and the rest. S0-08's test is written directly in Rust at R8 (OD-25 move 1). **S3–S6 tests are born in Rust** in their own waves; they are not in the ledger. The support files (`test/support/*.ts`, 10 files) are ported first into `sherpa-test-support`.
- **Layout.**
  - Unit tests sit beside the pure code (`#[cfg(test)]`).
  - Integration tests go in `crates/sherpa-engine/tests/<area>.rs`, one per vitest file with the same stem. Each test function is named after the TypeScript title and annotated `// ts: "<file> > <describe> > <title>"`.
  - `tests/audit/correctness.rs` holds the 11 audit tests; `tests/resume/` holds the kill-mid-step tests; `insta` snapshots cover CLI and packet texts.
- **How a test is ported:**
  1. Lift its served answers (R0-03).
  2. Make it a differential case where its steps are reachable through the CLI or RPC.
  3. Port it as a Rust test with **the same assertions**, using the lifted recording. A weakened assertion is a parity defect.
  4. Internals that the CLI and RPC cannot reach become unit tests plus a probe property.
- **Parity ledger** `diff/parity.toml`, generated from the vitest JSON: one entry per TypeScript test, which is one of:
  - `rust = "<test path>"`;
  - `diff = "<case id>"`;
  - `waived = {reason, kind}`, where kind is one of `node-only`, `dead-code`, `superseded-by <test>`, `merged-into <test>`.

  `cargo xtask parity` (CI) fails on a missing entry, on a named Rust test that `cargo nextest list` does not know, or on an ignored one.
- **Targets (go/no-go):**
  - 100 % of entries accounted for;
  - ≥ 95 % `rust` or `diff`;
  - every waiver reviewed by the owner in the R8 report;
  - **the 11 audit tests and every S0–S2 and R0 test are `rust`, with no waiver.**

  A secondary signal, not a gate: line coverage per module (vitest v8 at `ts-oracle`, `cargo-llvm-cov` in Rust). A Rust module more than 10 points below its TypeScript counterpart gets tests or a reason.

#### Go/no-go for deleting Node (all must hold; accepted by the owner)

The Node removal has two steps (OD-29):
- **(a)** S7-R9 deletes the Node **engine**. Items marked (a) are recorded in the R8 report and accepted before R9.
- **(b)** S5-08 deletes the pack `.mjs` scripts and the last Node runtime need. Items marked (b) are recorded in the S5 report.

1. **(a) Differential:** 0 diffs **after parsing and N1–N13** on C1–C9 on macOS (reference) and Ubuntu; **7 consecutive** clean nightly random-seed runs; every normalisation rule reviewed.
2. **(a) Self-determinism:** oracle-vs-oracle and Rust-vs-Rust clean on the whole corpus; the Rust engine's hashes are stable across runs.
3. **(a) Interpreter:** every stored `vectors.json`/`walks.json` is reproduced as data; mutation scores are equal.
4. **(a) Prompts:** the call log is equal as content (N13) for every G0 case and every C4 flow.
5. **(a) Protocol:** `rpc.describe` is equal as data; the generated docs have the same content.
6. **(a) Tests:** the parity targets are met; the 11 audit tests, the kill-mid-step suite and every S0–S2 test are green in Rust; `cargo clippy -D warnings`, `fmt` and `deny` are clean.
7. **(a) Sample and hashes:** canonical hashes identical to the oracle's on the whole corpus (unit keys, lock body and input hashes, packet and approval hashes; OD-31); after R9's formatting re-freeze, the Rust `ir check`, `drift`, `ir replay` and `replay` exit 0 on a clean clone, with no model call and no re-lock.
8. **(a) Owner shadow runs** with real Xcode and Gradle (no model) are clean at R5 and R8. The pack scripts still run through `{node}` and give exec logs equal to the oracle's.
   **(b)** In S5-08, `pack-tool` has run once on real tools (G5 dry run, a library build), on the owner's Mac.
9. **(a) BUG ledger** reviewed: each entry has a post-cutover item; no open security or data-loss entry.
10. **(a) Performance:** no command is slower than Node on the sample and on C6 (+25 features), p95 of 5 runs.
11. **(b) No Node anywhere:** after S5-08 no CI job installs Node; `git grep -nE '\{node\}|\.mjs|setup-node'` outside history is empty; the `needs-node` test tag is gone; `cargo xtask ci` and the sample checks pass on an account without Node, with no test skipped.

Removed by OD-30: byte-identical file formatting across engines (canonical hashes stay identical, OD-31), mixed chains, reading projects written by the Node engine, the legacy-pack refusal, the IDE gate.

**If the rewrite stops.** At R2 or later, before R9: `sherpa/rust` is not merged, and S3–S6 resume in TypeScript from `ts-oracle` (proposed default, owner may change). After R9 there is no rollback: S3–S6 are Rust only. `ts-final` stays a reference tag, with no promise that it reads Rust-written files (OD-30).

#### Cutover and cleanup inventory

The step column says when each row happens: **(a)** S7-R9 (the Node engine); **(b)** S5-08 (pack scripts, the last Node runtime need); **I** Stream I (IDE).

| Step | Path | Action | Replaced by |
|---|---|---|---|
| (a) | `package.json`, `package-lock.json`, `.nvmrc`, `tsconfig.json`, `vitest.config.ts` | delete | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, `.config/nextest.toml` |
| (a) | `src/**` (`cli/`, `core/`, `server/`; 98 files today) | delete | `crates/**` |
| (a) | `test/*.test.ts` (56 today, plus the S0–S2 files), `test/support/*.ts` (10), `test/audit/correctness.test.ts` | delete | `crates/*/tests/**`, `crates/sherpa-test-support` |
| (a) | `test/fixtures/**` (data: `library/`, `packs/`, `steps/`) | **keep in place** | read by the Rust tests |
| (a) | `scripts/protocol.ts` | delete | `cargo xtask protocol` (generated sections of `docs/protocol.md` from `sherpa-protocol`; `--check` in CI replaces `test/protocol.test.ts`) |
| (a) | `scripts/schema-reference.ts` | delete | `cargo xtask ir-reference` (`docs/ir-reference.md` from `schemas/ir/*.schema.json`; `--check` replaces `test/docs.test.ts`) |
| (a) | `scripts/replay.ts` | delete | `sherpa replay` in CI's clean-clone job |
| (a) | `scripts/judges.ts`, and the copy and project builders added by S0-15/S0-07 (e.g. `scripts/*copy*.ts`, the synthetic builder) | delete after port | `cargo xtask judges`, `cargo xtask prepare-copy`, `cargo xtask synth` (R7); `cargo xtask clarify-copy` replaces running `docs/m9/proposal/clarify.ts` |
| (a) | `scripts/ide-client.ts` | delete | C4 RPC script during S7; the IDE's `sherpa-client` is the reference client |
| (S2) | `scripts/change.ts`, `scripts/e1.ts` | deleted in S2 (OD-25 move 3) | `sherpa flow …` |
| (a) | `scripts/e0.sh`, `scripts/e1.sh`, `scripts/demo-m1.sh` | delete (history; their reports and decisions stay) | — |
| (a) | `scripts/demo.sh` | rewrite `npm run sherpa --` → `sherpa` | — |
| (b) | `packs/*/scripts/*.mjs` (12) and `examples/notes/.sherpa/packs/*/scripts/*.mjs` (12); the `{node}` lines of both `pack.yaml` and of the sample's pack copies; the `{node}` placeholder and its `node` lookup in `sherpa-engine::generate::adapter`; the `needs-node` test tag | delete in S5-08 (with packs 0.4.0) | `{sherpa} pack-tool` (Rust) |
| (a) | `dist/`, `node_modules/` (ignored outputs) | gone; `.gitignore` entries `node_modules/`, `dist/`, `*.tsbuildinfo` → `target/` | `target/` |
| (a) | `.github/workflows/ci.yml` jobs `test`, `replay` and S0-14's macOS Node job | replace | S7 CI jobs below |
| (b) | the `setup-node` step that the macOS `rust` job keeps for `needs-node` tests | delete | — |
| (a) | `sherpa __probe` (both engines), `SHERPA_RECORD_SERVED`, `crates/sherpa-diff`, `diff/**`, the oracle worktree logic in xtask | delete after converting `diff/regressions/` | — (`SHERPA_CALL_LOG` and `SHERPA_TOOLS` **stay**) |
| (a) | `README.md` (install, commands block, layout table), `CLAUDE.md` (Commands, CI, generated documents, Architecture "TypeScript, Node ≥ 22, ESM", conventions), `docs/sherpa.md` (Italian: stack, commands, §9.1 private npm package, Appendix A), `docs/ide-guide.md` (§3 how to start the engine: `npx tsx …` → `sherpa serve`), `docs/protocol.md` and `docs/ir-reference.md` (their "written by `npx tsx scripts/…`" lines, through the generators), `docs/parallel.md` | rewrite the commands and the stack | — |
| (b) | `docs/packs.md` (`{node}` → `{sherpa}`, `pack-tool`), `CLAUDE.md`/`README.md` lines that still say Node is needed for pack scripts | rewrite | — |
| (a) | Standing rule §2.1-12, §2.2 questions 1–2, §7, §10 of this plan | the commands become `cargo xtask protocol`, `cargo xtask ir-reference`, `cargo nextest run`, `cargo xtask ci` | — |
| I | **IDE (Stream I, not R9):** `sherpa-client/src/discover.rs` (`NoNode`, `OldNode`, `check_node`, `file_url`, `RepositoryBuild`, `RepositorySources`, `stale`/`newest`), `sherpa-testkit` `Sample::engine` (`node` on `PATH`), `xtask/src/package.rs` (bundle the engine), `xtask/src/generate.rs` + `fixtures/rpc-describe.json` codegen (if OD-21), `ide/README.md` install, `docs/ide/plan.md` §7.1 (D6), the IDE CI workflow | per RQ-39…RQ-48 | — |

**What stays:**
- `schemas/` (still the source of validation and of `docs/ir-reference.md`);
- `packs/` (templates, YAML, rules, skills; no scripts after S5-08);
- `prompts/`, `profiles/`, `evals/`;
- `examples/` (the frozen sample with its generated code, the strongest golden);
- `test/fixtures/`, `LICENSE`, `docs/decisions/`;
- all history, unchanged, including the scripts inside `docs/m0/cel-conformance/harness/*.mjs` and `docs/m9/proposal/clarify.ts`, and `docs/followup/audit/correctness.test.ts`. These are documents and are never run. Their runnable successors are `cargo xtask cel-conformance` and the Rust audit tests.

#### S7 CI (macOS reference, Ubuntu signal)

While both engines exist (`sherpa/rust`, R1–R8):

| Job | Runner | Blocking | Steps |
|---|---|---|---|
| `rust` (reference) | `macos-latest` | yes | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo nextest run --workspace` (unit, integration, audit, resume, snapshots); `cargo deny check`; `cargo xtask parity` |
| `rust-ubuntu` (portability signal, OD-13) | `ubuntu-latest` | yes; a Linux-only failure may be waived by decision | same |
| `oracle` | macOS + Ubuntu | yes | the TypeScript jobs at `ts-oracle` (`npm ci`, typecheck, test, sample checks, clean-clone replay) |
| `differential` (PR) | macOS + Ubuntu | yes | build the oracle (cached) and Rust (release); `cargo xtask diff --suite pr` (C1, C2, C3, a C4 subset, C5 5k, C7 10⁴, C9); diff reports uploaded |
| `differential-nightly` | macOS (schedule) | reports | full C1–C9, C7 at 10⁶ with fixed seeds plus one logged random seed |
| `sample` | macOS | yes | Rust `sherpa ir check | drift | ir replay --root examples/notes`; `sherpa replay` on a `git clone --no-local` second clone (D1, 0071) |
| `docs` | Ubuntu | yes | `cargo xtask protocol --check`, `cargo xtask ir-reference --check` |

After the cutover (step (a)), `rust`, `rust-ubuntu`, `sample` and `docs` remain for S3–S6. Until S5-08, only the macOS `rust` job installs Node, and only for the `needs-node` tests (pack scripts on real tools). After S5-08 (step (b)) no job installs Node. `ssh-keygen` is present on both runners. The session never pushes, so `cargo xtask ci` runs the blocking steps locally, and each report quotes its output.

#### Effort (Opus session-days on the subscription; no model calls)

A **session-day is a unit of agent work** (roughly one full working session of the coding agent), not a calendar day. No calendar date follows from these numbers: how many fit in a week depends on the subscription limit and on how quickly the owner answers at the stops.

| Slice | Size (TypeScript today → at `ts-oracle`, after S2 + R0) | Session-days (after OD-30) | Before OD-30 |
|---|---|---|---|
| R0 TypeScript pre-wave | +~0.8k lines (R0-07 reduced; R0-08/09/10/12 elsewhere) | 2 | 2–3 |
| H harness + workspace + CI | ~3k lines of new Rust (parsed comparison, N1–N13) | 4–5 | 4–6 |
| R1 foundations | ~0.8k + YAML parse with ranges, own emitter, regex adapter | 3–5 | 5–7 |
| R2 IR static | ~3.8k (CEL facade is the long pole; IR editor designed for Rust) | 5–7 | 7–9 |
| R3 interpreter | ~2.4k | 4–5 | 4–5 |
| R4 generation | ~2.6k | 4–5 | 5–6 |
| R5 gates/packets | ~4.8k (grows in S1–S2) | 6–7 | 7–8 |
| R6 model/G0 | ~1.8k | 4–5 | 4–5 |
| R7 spec and flows | ~6.8k (rewritten by S1–S2); no mixed chains | 8–10 | 9–11 |
| R8 CLI/server | ~2.5k | 4–5 | 4–5 |
| R9 cutover, formatting re-freeze, docs | — | 3–4 | 3–4 |
| **Total** | ~25.5k → ~28–30k; 616 → ~680 tests | **47–60** | 54–69 |

The contingency, not included in the total, is +1–2 session-days for the `cel-core` patches. The Document-model contingency is gone (OD-30). The smaller oracle (S3–S6 no longer ported, OD-29) is expected to put the slices at the lower end of each range. S3–S6 cost their own effort in Rust, once, inside their waves; it is not part of this table. Writing them in Rust should take about what TypeScript would have, since the Rust crates already exist after S7. **Re-plan trigger:** if R1–R5 together exceed 32 session-days, the R5 report re-estimates R6–R9 and the owner decides whether to continue.

#### S7 risk register

| # | Risk | L / I | Mitigation | Detected by |
|---|---|---|---|---|
| SR-1 | Rust's IR editor loses comments or is nondeterministic → noisy diffs in people's IR files; replay mismatches within the Rust engine | L / M | comment-preserving editor; property tests (edit → parse → same data, comments kept); Rust replay reproduces its own `to` hashes | C7, R2 |
| SR-2 | interpreter, vectors or walks differ **as data** → different behaviour of G3/G4 | M / H | insertion-ordered CEL maps where order is semantic (vendor patch); mulberry32 exactness; R3 gate as data; early R3 spike before the R2 stop | R2, R3 |
| SR-3 | CEL drift (checker accepts more, evaluator edge cases, error texts) | M / M | vendored `cel-core` with two patches; facade strictness; typed property suite; `cel` 0.16 second oracle; conformance subset; R0-05 owns texts | R2 stop |
| SR-4 | prompts assembled differently, invisible to G0 | H if unaddressed / H | R0-01 call capture (prompt content compared, N13); `assembly` group in Rust (R6); G0 re-accepted on Rust at S3-01 | R6 |
| SR-5 | the oracle moves (late S fixes, owner changes during the port) | L / H (S3–S6 no longer change the TypeScript engine, OD-29) | `ts-oracle` freeze after S2 + R0; bug-for-bug ledger; exceptions only by decision | process |
| SR-6 | `cel-core` abandoned (single maintainer, young) | M / M | vendored at a fixed commit; facade isolates it | — |
| SR-7 | JSON Schema error sets differ from ajv's (27/600 after filter) | H / L | wording table + cascade filter; own subset validator if needed | C5 |
| SR-8 | JS semantics slip where they change behaviour or hashes (canonical-JSON key order, ECMAScript numbers, UTF-16 sort inside `hashOf`; number precision above 2^53; `toFixed` in texts; UTF-16 offsets) | M / H | `sherpa-js` property tests; `Utf16Pos` newtype for offsets | C7 |
| SR-9 | JS regex semantics for data patterns | M / H | `regress` for all data-supplied patterns; pattern corpus from packs + fuzz | C5, C7 |
| SR-10 | Xcode/Gradle handling (argv, env, timeouts, SIGTERM, output parsing) | M / H | exec-log equality; owner shadow runs at R5 and R8 | shadow |
| SR-11 | server concurrency, cancel, watcher timing, coalescing | M / M | per-call comparison (N8); deterministic watcher tick under test | C4, C8 |
| SR-12 | process-global state with history-dependent results | M / M | R0-13 inventory; same scope in Rust; identical RPC histories | C4, C8 |
| SR-13 | (dropped by OD-30: no existing projects to keep working) | — | — | — |
| SR-17 | judge experiments (E1–E10) and the real-sample freeze wait for the rewrite (OD-29) | M / M | smaller S7 after OD-30; R2 early exit with S3–S6 resuming in TypeScript; `xtask judges` ported in R7 so S3 starts right after R9 | R2, R5 |
| SR-18 | Node lingers as a runtime need for pack scripts until S5-08 | H / L | `needs-node` tests tagged and skipped with a reason when Node is absent; clear engine message; step (b) inventory and go/no-go 14 | R9, S5-08 |
| SR-14 | scope creep ("while porting, fix X") | H / M | no behaviour change in S7; BUG ledger; fixes after cutover | reviews |
| SR-15 | effort overrun | L / M | re-plan trigger at R5; R2 go/no-go can stop the rewrite, and S3–S6 then resume in TypeScript (proposed default) | R2, R5 |
| SR-16 | binary size / embedded sample | L / L | assets compressed; size reported at R8 (assumed 15–25 MB) | R8 |

#### Decisions to record (`docs/decisions/NNNN-*.md`, next free numbers)

1. NNNN-rust-rewrite-strategy: vertical slices + differential dual-run; production strangler and NAPI refused; port from `ts-oracle` (S2 + R0); no behaviour change during S7; the order of OD-29.
2. NNNN-rust-architecture: workspace (OD-20), crates and dependency direction, sync core with async edges, `Ctx`, the method table (OD-21), lints (no `env::var`, `SystemTime::now`, `Command` or `rand` outside their owners).
3. NNNN-oracle-hooks: R0-01…R0-07, R0-11…R0-13 (and where R0-08/09/10 went).
4. NNNN-differential-harness: behaviour observations compared after parsing, N1–N13, corpora, stop rules (OD-30).
5. NNNN-bug-for-bug: the freeze and the BUG ledger.
6. NNNN-js-semantics: what JS semantics are kept because they change behaviour (number precision, `toFixed` in texts, UTF-16 lengths and offsets, ECMAScript regexes for data patterns); code-point order (OD-28 as amended by OD-30); no formatting parity (OD-30).
7. NNNN-yaml: parser contract (data + ranges), Rust's deterministic emitter, the comment-preserving IR editor; no eemeli compatibility and no operation-log epoch (OD-30).
8. NNNN-cel-profile: the CEL the IR uses as cel-js 8.0 behaves on it; vendored `cel-core` with its patches; strictness rules.
9. NNNN-pack-tool (written in S5-08, in Rust): `{sherpa} pack-tool`; packs and the sample changed directly (OD-22, OD-29, OD-30); until then, `{node}` resolved to `node` on `PATH` (recorded at R4).
10. NNNN-engine-distribution (R9), with the diagnostic version string of S6-10: one `sherpa` binary with embedded assets and sample (OD-23); bundled in the IDE app (Stream I).
11. NNNN-test-parity: the ledger and its targets.
12. NNNN-node-removal: the go/no-go and its evidence, step (a) at R9; an addendum or a second decision records step (b) at S5-08.

**S7 exit (Stream S continues with S3 in Rust):**
- every S7 item done or waived by the owner;
- go/no-go items (a) accepted, and step (a) of the inventory done;
- every queue entry exists for every IDE-visible change of S7 (RQ-39…RQ-48 at least, each naming the slice that produced it);
- `docs/followup/reports/S7.md` written;
- stop for the owner, who gives the go-ahead for S3.

From here on, S3–S6 are written in Rust only. The owner's merge (OD-17) comes after S6.

### 5.4a S3–S6: build before Stream I, measure after it (OD-33)

S3–S6 keep their items, numbers and acceptance; OD-33 only moves when each runs.

| Part | Items | Runs | Model use |
|---|---|---|---|
| **Build** (before Stream I) | S3-05, S4-01, S4-02, S4-03, S4-04, S4-05, S4-06, S4-07, S4-08 (the verdict record and flake rate; not its canary), S4-09, S4-11, S4-12, S5-04, S5-05, S5-07 (removing `budgets`), S6-01, S6-02, S6-04, S6-05, S6-07, S6-08, S6-09, S6-10 | after S7-R9, in dependency order | none: scripted tests only; a changed prompt is tested with stand-ins and is not accepted for real use yet |
| **Measure** (after Stream I) | S3-01, S3-02, S4-10, S5-01, S5-02, S5-03, S5-06, S5-07 (the cost runs), S6-03, S6-06, S4-08's stability canary, S5-08 | after Stream I's final report | one batched set: the G0 re-accepts of every prompt changed since `ts-oracle` (S3-01's included), E1–E10, the cost runs, the canary, the full crash-recovery harness (`SHERPA_RESUME=1`) |

- **Branches:** the build part ends with its report and the owner's merge of `sherpa/followup` (as S6 did before); the measure part runs on `sherpa/measure`, cut from `develop` after Stream I.
- **What may still reach the IDE after Stream I:** an experiment that changes a threshold, a model or the policy's mode changes configuration the IDE shows generically. If one shows that a judge's output must change, the change is an ordinary item queued for Stream I-2 (§6.3).
- **Dependencies kept:** S4-08 after S3-05; S4-11 after S4-12; S5-06 after S5-03, which follows S5-01; S5-08 after S4-06 and S4-09. CR-1 (§6.3) comes after the measure part: it builds on S5-01 and S6-06.

### 5.5 Wave S3: judge measurement and routing

Goal: stored, replicated data on the chain, on a **copy** of the sample with the approved freeze (0165) applied (OD-4), then the offline analysis that tunes S2-02's routing. **Written and run on the Rust engine** (OD-29): the harness is `cargo xtask judges` (ported in S7-R7), and the copy is prepared with `cargo xtask clarify-copy` and `cargo xtask prepare-copy`. Model use on the subscription (OD-1): E1 ≈ $23 notional plus one G0 re-accept (≈ $2.4–3.1). Continue after the report.

#### S3-01 E1: full-capture replicate of today's configuration
- **Traces:** J-7, J-12, J-16; report-m9 §8.4.
- **Fix:** prepare a copy of the sample with the freeze proposal of 0165 applied (`cargo xtask clarify-copy`, the S7-R7 port of `docs/m9/proposal/clarify.ts`), `Q-1` handled (S0-15) and G0 accepted on the copy (a recorded act, P-D); with S0-03 records on, run today's chain (verifier Haiku low, probe Haiku medium, reviewer Fable high) on tuning + sound files, 5 readings (reviewer 3 on port files). Per §8 rules; report per tier as well as per model (P-F, mapping today's models to tiers).
- **Acceptance:** per-reading recall and false blocks with Wilson 95% intervals; k-of-n curves computed offline; per-class tally of what carries the seen-not-found cases (tuning only; held-out counts only).
- **IDE impact:** none.
- **Depends on:** S0-03, S0-04, S0-05, S0-06, S0-15, S0-19, G0 re-accepted after S0's schema changes; S7-R9 (the Rust engine with `cargo xtask judges`, `clarify-copy` and `prepare-copy`, OD-29). **Decision:** OD-1 (subscription), OD-4 (copy with the freeze applied), OD-2 (suite access, §0.2-8).

#### S3-02 E2: the cost and value of asking, offline
- **Traces:** J-1, E2; OD-7 (decided: route to the person).
- **Fix:** a Rust analysis over E1's records (`cargo xtask judges --analyse`, with `proptest`-checked interval code) computes, for each former advisory class: how many questions per file S2-02 creates, how many of them land on seeded defects (recall gained) and how many on sound files (false questions); plus dedupe "blocking wins". It proposes thresholds for which classes are always asked and which are asked only when the evaluator (S4-11) is unsure. Notional $0.
- **Acceptance:** a table per class with intervals in the S3 report; the threshold proposal is pre-registered (§8.3) before S2-02's configuration is changed.
- **IDE impact:** none.
- **Depends on:** S3-01. **Decision:** OD-7.

#### S3-03 (moved)
Routing findings to the person is decided (OD-7) and implemented in S2-02. Traceability: J-1, J-2 (part), J-5.

#### S3-04 (moved)
Implemented in S2-03. Traceability: J-2.

#### S3-05 A committed verdict record per artifact
- **Traces:** J-16, J-17 (G1/G3 later in S4-08).
- **Evidence:** judge calls cached per machine and git-ignored (`runner.ts:191-200`, `.gitignore`); a new machine or CI re-samples, so ~1 file in 3 can flip (stability 41/60).
- **Fix:** `.sherpa/verdicts/G2-<ir>-<hash12>.yaml` with the N samples' findings and the aggregated verdict, keyed by artifact hash and judge-config fingerprint (role group, 0070) and `samples`; any machine reads it instead of re-calling; invalidated when any key part changes. Report stability as agreement of aggregated verdicts across independent N-sample runs.
- **Acceptance:** tests: second machine (fresh cache) replays the verdict with zero calls; a changed fingerprint invalidates it.
- **IDE impact:** gate results gain `replayed: true | sampled (k/n)`; show verdict provenance. Queue RQ.
- **Depends on:** S0-05. **Decision:** none (it changes what is committed: mention in the S3 report).

### 5.6 Wave S4: new judges, model and effort scale

Goal: cover the defect kinds no blocking judge looks for, then buy capacity only where it helps. **Written in Rust** (OD-29): each new judge, role and check is a Rust module with Rust tests (scripted provider, `insta` for prompts and packets). Experiments run on the subscription without per-experiment approval (OD-1), pre-registered (§8.3). Any new role or prompt needs G0 cases first (0076: an unmeasured judge is advisory; under P-A an advisory judge's findings are questions).

#### S4-01 Blind-scenario judge (E4)
- **Traces:** J-9 (1), J-8 (wrong guard, missing requirement, intent contradiction).
- **Fix:** at G2, ask the scenario writer (`prompts/scenario-writer.md`, which never sees transitions or guards) for K fresh scenarios from the brief and vocabulary; run them in the interpreter; a scenario that fails on the draft is program-checkable evidence (step, expected, computed, origin decision quoted). Rule: a question to the person when ≥ 2 of K samples fail at the same element with expectations tracing to the same brief statement; a single failure is a lower-priority question (S2-02). Reuse G0 case `notes-scenario-blind`; add tuning cases of the target kinds.
- **Acceptance:** scripted tests for the rule; E4 numbers (§8).
- **IDE impact:** new finding kind with a step diff ("this scenario came from brief R-n"); queue RQ.
- **Depends on:** S2-02. **Decision:** OD-1.

#### S4-02 Intent judge (E5)
- **Traces:** J-9 (2), J-4.
- **Fix:** new role `intentJudge` (add it to the role table of `sherpa-model` and the case roles of `sherpa-engine::eval`, the Rust ports of `ROLE_PROMPTS` and `CASE_ROLES`, and to the config schema; declares a tier, S4-12): input brief statements + decisions + the behavior packet + the IR; output per statement `consistent | contradicts | absent` with a brief quote, a packet/IR quote and the element; both quotes checked by `containsQuote`; a verified `contradicts` may block under 0012, `absent` is a question. G0 case first. (The independent evaluator of S4-11 is a different role with a different context.)
- **Acceptance:** scripted tests; G0 case accepted (subscription); E5 numbers.
- **IDE impact:** new finding kind (two-column brief ⇄ behaviour card); queue RQ.
- **Depends on:** S2-02. **Decision:** OD-1.

#### S4-03 Surviving mutants on changed elements block
- **Traces:** J-9 (3), J-8 (weak scenario), P3.
- **Evidence:** mutation survivors are warnings (`g2.ts:528`); score blocks only under `limits.mutationScore` (`:526-532`).
- **Fix:** a surviving mutant on an element this version changed is a blocking diagnostic at G2 (deterministic, no model); `enabledWhen` mutants observable via view tests return to the score where M14 allows.
- **Acceptance:** tests on a seeded weak-scenario draft; the sample's frozen versions unaffected (they are frozen; check the next bump in a copy).
- **IDE impact:** new blocking diagnostic kind; shown like other diagnostics. Queue RQ only if the IDE filters kinds.
- **Depends on:** none (deterministic; may be done earlier). **Decision:** none.

#### S4-04 Boundary vectors from the brief
- **Traces:** J-9 (4).
- **Fix:** where a brief statement is numeric or textual ("≤ 120 code points", "not blank"), derive boundary vectors for the type's invariant and run them in the interpreter; a mismatch is program evidence. Start with a small grammar of statement shapes; anything unparsed is skipped and counted.
- **Acceptance:** tests on the sample's title/body limits.
- **IDE impact:** new diagnostic kind. **Decision:** none.

#### S4-05 Composition checks
- **Traces:** J-6.
- **Fix:** linker checks: each feature's required port wired to one instance when the brief or a decision says "shared"; every brief-named feature reachable from an entry; plus the intent judge on compositions (S4-02).
- **Acceptance:** tests with seeded wiring defects.
- **IDE impact:** new diagnostics. **Decision:** none.

#### S4-06 Port contracts say what a failure leaves
- **Traces:** J-9 (5), report-m9 A3, freeze proposal.
- **Fix:** schema field `effect: none | partial | unknown` per port error and for `timing.onTimeout`; a check that every error has one. Schema change → `docs/ir-reference.md` regenerated, G0 re-accept, and the sample's port gains the field only through the owner's freeze (OD-4).
- **Acceptance:** schema and check tests; the sample keeps passing (field optional until the real freeze S5-08, then required by a version check: say which).
- **IDE impact:** IR view shows a new field (YAML-first: no special code); queue RQ only for the storyboard if it reads ports.
- **Depends on:** none. **Decision:** OD-4 (the sample gains it at S5-08).

#### S4-07 The reviewer reads what the probe reads, and its out-of-scope findings reach a person
- **Traces:** J-18, J-5, report-m9 §9.2 B4.
- **Evidence:** `risk.ts:56` gives `ir-semantics` but not `probe-reading`, and no brief.
- **Fix:** add `probe-reading` and the brief to the reviewer's system prompt; reviewer findings that fail only the element-scope test become questions to the owning file (S2-02). Prompt change → G0 for the reviewer. The reviewer stays G2-only for lowered risk (OD-19) until E7 shows value.
- **Acceptance:** scripted tests; G0 risk cases (S0-06) pass.
- **IDE impact:** as S2-02. **Decision:** OD-12, OD-19.

#### S4-08 Stability outside G2
- **Traces:** J-17.
- **Fix:** apply S3-05's verdict record and N-sample rule to G1's checks and G3's checklist verifier; for G4/G5 tools, re-run once on failure and record `flaky`; a flake rate per pack command in `sherpa metrics`; a stability canary (two cold N-sample runs on a sample copy, next to 0072's canary), run during this programme on the subscription (OD-1); a **scheduled** canary after the programme needs the owner's go-ahead (§2.1-10).
- **Acceptance:** tests with stand-in tools that fail once.
- **IDE impact:** layer results gain `deterministic | sampled (k/n) | tool (flaky ×m)`; queue RQ.
- **Depends on:** S3-05. **Decision:** OD-1.

#### S4-09 The Markdown view shows everything the YAML says
- **Traces:** N-6 (freeze proposal "engine gap found on the way"), J-4 (the probe's two readings mix view rendering with ambiguity).
- **Fix:** the Markdown projection renders error field descriptions (and audit other fields the view drops, listing them); the sample's committed views are regenerated with the real freeze (S5-08, OD-4). Split the probe experiment into view-invariance (YAML vs Markdown) and self-consistency (N samples of one view), per J-4.
- **Acceptance:** projection tests; a list of dropped fields, each rendered or justified.
- **IDE impact:** the IDE shows `ir.read {view: "markdown"}` as returned: no code change; fixtures refresh. Queue RQ (fixtures).
- **Depends on:** none. **Decision:** OD-4.

#### S4-10 The capacity experiments E3, E6, E7, E8
- **Traces:** J-10, J-11, E3, E6, E7, E8; OD-12.
- **Fix:** run per §8 after S4-01/S4-02, using S0-05 knobs and reporting per tier (S4-12); adopt the cheapest configuration that passes, per pre-registered rules. E7's rule is fixed (OD-12): **Opus 5.5 high replaces Fable high if its recall on the layer-1-clean risk cases is not worse beyond the confidence interval; the reviewer becomes advisory (its findings questions, P-A) if no arm beats the probe on those cases; Fable stays only if uniquely better.**
- **Acceptance:** each experiment's report with intervals and the decision it produced (decision files).
- **IDE impact:** none (config).
- **Decision:** OD-1, OD-12.

#### S4-11 The independent evaluator (P-E)
- **Traces:** P-E (OD-18); J-4 (probe lacks intent), J-12, S-7 (passes need no evidence); the policy P1–P8 (`policy.ts`).
- **Fix:** a new role `evaluator`, model-agnostic: it must be configured with a model that is **not** the one that wrote or revised the change's IRs (the engine refuses a config where the evaluator's model equals the IR writer's or reviser's, unless the project explicitly allows it with a reason; prefer another tier or provider, P-F). Clean context: no transcript, no iteration history, no judge findings; it sees only the brief, the IRs (YAML and behavior packet) and the programs' evidence (deterministic checks, vectors, walks, mutation score, blind-scenario results). Output: per brief statement and per changed element, `confident | not-confident` with quotes checked by program, and an overall verdict. The policy's conditions P1–P8 become inputs and outputs of this evaluation; the policy never approves. Its "not-confident" items become questions (S2-06). G0 cases first; calibration in E10 (§8).
- **Acceptance:** scripted tests: the clean context contains none of the forbidden inputs (assert on the prompt); the same-model config is refused; G0 case accepted; E10 report.
- **IDE impact:** the green-light packet shows the evaluator's verdict; "why not yet" questions in `waiting`. Queue RQ.
- **Depends on:** S2-06, S4-12. **Decision:** P-E.

#### S4-12 Model tiers per gate and role (P-F)
- **Traces:** P-F (OD-12 addition); J-10.
- **Fix:** config `tiers: {top, balanced, low}` → each a concrete `{provider, model, effort}`; each role and gate declares a default tier (e.g. evaluator top or balanced, verifier low, probe low/balanced, reviewer top, implementer low with escalation balanced); the developer maps tiers to models per gate (overrides per gate allowed), including other providers (the `openai-compatible` provider of 0040). The G0 role fingerprint uses the resolved model. Metrics and experiment reports group by tier and model.
- **Acceptance:** tests: tier resolution, per-gate override, fingerprint change on remap; a sample copy runs with a remapped tier using the scripted provider.
- **IDE impact:** settings may show the tier map (not in IDE v1 scope unless the owner asks); queue RQ "show which model each gate used" in provenance.
- **Depends on:** S0-05. **Decision:** P-F.

### 5.7 Wave S5: measurement validity and policy

**Written in Rust** (OD-29). The harness reports (Wilson intervals, P7) live in `cargo xtask judges` and `sherpa-engine::policy`. S5-08 also completes step (b) of the Node removal (`pack-tool`, packs 0.4.0).

#### S5-01 Grow the suite
- **Traces:** J-12.
- **Logistics (T8, 2026-12-14):** the suite is at `~/Projects/sherpa-blind/` (`f/` = the 40 existing cases with `split.yaml`, `f/tools/check.ts`, `f/tools/split.ts`; `g/` = stream G). New defects come from a model of **another family** using `docs/followup/suite-generation-prompt.md` (Part A: 20 per plan class + 15 port-contract + up to 5 composition, ids `x-NNN`; Part B: 6 new app briefs that become independent samples for sound files). The owner hands the output over as files; it is placed in `sherpa-blind/x/cases/` without printing, checked with `f/tools/check.ts` (report pass/fail counts and failing ids with check codes only), split with a recorded seed into tuning/held-out (≈ half each, held-out ids never printed), and failing cases go back to the external chat through the owner. The executing session reads only tuning cases and sound files (0108). Owner-written domain cases are not required.
- **Tools after the rewrite (OD-29):** `f/tools/check.ts` and `f/tools/split.ts` are the suite's own TypeScript tools and live outside the repository. Running them needs Node on the owner's Mac, which is not an engine dependency. If the owner prefers no Node at all, port them as `cargo xtask suite check|split <path>` in this item. They read the suite folder, print counts and IDs only, and follow the same held-out rules; acceptance is the same pass/fail counts and the same split as the TypeScript tools on the existing 40 cases. Recommended.
- **Fix (OD-2):** the suite stays **outside** the repository. Grow it to ~150 defects (≥ 30 per plan kind × 4 plus ≥ 15 each for port-contract and composition): **~75 tuning, ~75 held-out**, the held-out set rotated after each confirmatory run (used once); ≥ 30 **independent** sound files (counted by file, not variant: the pilot `examples/steps`, the freeze-proposal versions, blind-agent files from new briefs). Held-out cases are written by a **blind agent** that never shares them with this session (§2.1-19); ~10 domain cases are written by the owner or a person he names (ask who in the S4 report).
- **Acceptance:** suite manifest (counts per kind and per split, kept outside the repo; counts copied into the S5 report); independence statement per sound file.
- **IDE impact:** none. **Decision:** OD-2. **Model use:** ≈ $20–30 notional on the subscription (OD-1).

#### S5-02 Report with intervals; judge P7 on the lower bound
- **Traces:** J-12, J-7.
- **Fix:** every harness and G0 report gives Wilson 95% intervals, per-reading and aggregated, per kind and per tier; P7 (`policy.ts:249-258`) reads the suite's lower confidence bound, not 1–2-label per-role cases.
- **Acceptance:** report tests; P7 tests.
- **IDE impact:** if the IDE shows any recall number (IDE v1 does not), it must show the interval. **Decision:** OD-18 / P-E (LCB criterion).

#### S5-03 E9: the confirmatory run, once
- **Traces:** E9.
- **Fix:** freeze the configuration and rules, write the pre-registration (§8.3), run the whole suite including held-out, report, then retire the held-out set and commission a new one.
- **Acceptance:** the pre-registration commit precedes the run commit; the report compares with the pre-registered criterion only.
- **Decision:** OD-1, OD-18 (criterion LCB95 ≥ 0.85 on ≥ 120 defects, false-block bound on ≥ 30 independent sound files).

#### S5-04 A pass needs evidence; a traceability matrix; injection cases
- **Traces:** S-7.
- **Fix:** coverage and rule passes name the elements or lines that satisfy the statement, checked to exist; a deterministic RTM export (brief statement → elements whose `origin` cites it → scenarios that exercise them → units → tests) as `sherpa trace --json` (new read method `trace.matrix`); a G0 case with seeded prompt injections in IR prose and generated-code comments; strip comments from code before G3 judges read it.
- **Acceptance:** tests for each part; G0 case added.
- **IDE impact:** new read method (an RTM view is a candidate IDE screen, not v1). Queue RQ (binding only).
- **Decision:** none.

#### S5-05 Gate inputs come from committed records
- **Traces:** S-11, C-11 (gate part).
- **Evidence:** `reviewsSpent` counts G2 reviews from `runEvents(root)` (`g2.ts:640-652`); P8 reads run logs (`policy.ts:205,366`); `.sherpa/runs/` is git-ignored.
- **Fix:** write review counts and budget/iteration stops into committed records (`.sherpa/changes/CH-n/` or the findings file); a compact per-change cost summary committed at `done`.
- **Acceptance:** a clean clone computes the same `reviewsSpent` and P8 as the machine that ran the reviews.
- **IDE impact:** metrics no longer "from this machine's logs" (IDE label guard obsolete). Queue RQ.
- **Decision:** none.

#### S5-06 The policy becomes the high-confidence criterion (P-E)
- **Traces:** D-17, D-2, sherpa.md §5.8, report-m9 §7; OD-18.
- **Fix:** the policy never approves. After E9: if the pre-registered criterion is met (LCB95 ≥ 0.85 on ≥ 120 defects, false-block bound on ≥ 30 independent sound files), `greenLightReady` (S2-06) uses the evaluator's verdict (S4-11) as the high-confidence condition with the thresholds E9 validated; if not met, it stays conservative (more questions to the person). Record the outcome in a decision. Remove "attest without a person" from the code's vocabulary.
- **Acceptance:** tests of `greenLightReady` in both modes; the decision file.
- **IDE impact:** none beyond S2-06's.
- **Decision:** P-E (OD-18).

#### S5-07 Measure what changes cost on real app cases; remove the optional budget
- **Traces:** OD-11 follow-up; S-4, S-14, C-13; CR-1 OQ-3 (2026-12-16).
- **Fix:** run a set of representative changes (new feature, intent, backport, token, neutral) on a copy of the sample and on the pilot `examples/steps` once it has IRs, on the subscription; record per change: notional cost, calls, minutes, questions asked, by step and tier. **No cap is proposed:** the owner decided (CR-1 OQ-3) that no money or token limit exists. This item removes the optional `budgets.change` (OD-11) from the config schema and the engine, with a decision file; the cost table is the baseline that CR-1's meter reports against.
- **Acceptance:** the cost table with medians and 90th percentiles per change kind; no `budgets` key is accepted by the config schema.
- **IDE impact:** none (Stream I shows the running cost only).
- **Depends on:** S1-16, S2-01. **Decision:** OD-11 as amended by CR-1 OQ-3.

#### S5-08 Freeze the real sample (with `pack-tool`)
- **Traces:** OD-4, 0165, OD-19, sherpa.md App. A #21, N-1, N-6, S4-06; OD-22, OD-29, OD-30.
- **Fix:** on `examples/notes` itself, run the clarifications of 0165 as an ordinary flow under the new design: iteration (questions answered with the owner's approved texts), the green light given **by the owner** (the session prepares it and asks; it does not give the real sample's green light itself), apply, G3/G4 by programs. In the same change, change the packs (below), regenerate views (S4-09) and add the port `effect` fields (S4-06). CI's drift and replay must be green after it.
- **`pack-tool` and the end of Node at runtime (step (b) of the Node removal):** written **in Rust**, on the engine of S7.
  1. Replace the 12 pack `.mjs` scripts (488 lines: `declared`, `package`, `launch`, `library`, `check-registry`, `check-signing`, `check-keystore`) with a built-in **`sherpa pack-tool <verb> …`** (`sherpa-engine::packtool`). It runs the same `plutil`, `xcodebuild`, `security` and Gradle commands and prints the same `SHERPA-DECLARED`, `SHERPA-CHECK` and `SHERPA-CONTRACT` facts.
  2. `pack.yaml` uses `["{sherpa}", "pack-tool", …]` (the `{sherpa}` value of S7-R0-11). Remove the `{node}` placeholder and its `node`-on-`PATH` lookup from the engine (§5.4 S7-R4).
  3. Change the engine's packs and the sample's and fixtures' pack copies directly. There is no legacy handling and no re-copy advice (OD-30).
  4. Change the pack `version` value: it is part of every unit key (`sherpa-engine::generate::plan`, ported from `generate/plan.ts:267-273`), so the change invalidates generated units as intended. The number carries no compatibility meaning (OD-30).
  5. Accept G0's `packs` group once on a copy, on the Rust engine.
- **Acceptance:**
  - the sample re-frozen at its new versions, drift and replay clean, `Q-1` answered, no pre-M6a approval left counting;
  - `pack-tool` unit tests for each verb's output, with `insta` snapshots;
  - the Rust `ios-view-host` tests (macOS, real `plutil`) and the library and G5 tests run `pack-tool`;
  - `git grep -nE '\{node\}|\.mjs' packs examples test/fixtures` is empty;
  - the owner's shadow run of G5 (dry run) and a library build with real tools run `pack-tool` once;
  - no CI job installs Node (cleanup inventory, step (b));
  - the go/no-go items marked "(b)" in §5.4 hold.
- **IDE impact:** fixtures based on the sample must be refreshed. Queue RQ (RQ-30). `docs/packs.md` updated.
- **Depends on:** S1-17, S2-01, S7-R9 (the Rust engine), S4-06, S4-09. **Decision:** OD-4, OD-19, OD-22, OD-29, OD-30.

### 5.8 Wave S6: scale and operations

**Written in Rust** (OD-29), on the Rust server and engine; the benchmarks use `cargo xtask synth` (S7-R7) and `cargo bench` or nextest timing tests. S6 closes Stream S.

#### S6-01 Parallel model calls with a cap
- **Traces:** S-4.
- **Evidence:** every model call awaited in a `for` loop (no `Promise.all` over calls in `src/core`); E0: 1,975 calls in 138 min (~4.2 s/call).
- **Fix:** `limits.parallelCalls` (default 4, respecting provider rate limits; `claude-code` may need 1–2), applied to independent judge calls within a layer. In Rust this is bounded concurrency over the async providers (a `tokio` semaphore, joined in input order) behind the synchronous `Ctx::model()` adapter. Results and cache writes are ordered deterministically, so replay is unchanged.
- **Acceptance:** scripted tests with latency show wall time ≈ sum/cap; results and run-log order identical to sequential.
- **IDE impact:** progress events interleave (`done/of` still monotonic); queue RQ to check the progress bar. **Decision:** none.

#### S6-02 Scoped coverage, slice-level cache keys, predicted cost
- **Traces:** S-4, S-14 (prediction), J-10.
- **Evidence:** coverage is features × all brief statements (`g2.ts:261-263`); cache key holds whole files (`runner.ts:191-192`; prompts at `g2.ts:241,268`).
- **Fix:** map brief statements to features by program (sections, `origin` refs) or batch per feature; key caches on the element plus its closure; a read method `gate.plan {gate, artifact}` / `flow.plan {id}` that predicts calls, cost and minutes from labels and the price table (used by S1-16's `spent + predicted` check).
- **Acceptance:** tests: a domain edit no longer invalidates unrelated features' coverage cache; prediction within a stated tolerance on recorded runs.
- **IDE impact:** new read methods; the IDE's cost preview guard switches to them. Queue RQ. **Decision:** none.

#### S6-03 Stage once; light staging copies
- **Traces:** S-5 (machine time).
- **Evidence:** `resultPacket` → `staged()` copies the whole root (`result.ts:290-296`), skipping build folders (cold G3 builds) but not `node_modules`, `Pods`, `.sherpa/cache/calls`; `signResult` stages again (`:396`); caches copied back in full (`:302-306`).
- **Fix:** skip `node_modules`, `Pods`, `.sherpa/cache/calls` (link or read-through instead); keep build caches (copy-on-write where available); (reusing the packet's staged tree at the green light and the stage-then-swap apply are already in S1-02).
- **Acceptance:** timing test on the sample copy; identical Result hash.
- **IDE impact:** faster; no wire change. **Decision:** none.

#### S6-04 Retention
- **Traces:** S-13.
- **Fix (OD-19):** `sherpa gc` with defaults: `cache/` entries older than 30 days or beyond 2 GB (LRU) removed; `runs/` logs older than 90 days rotated; it **never** touches committed records (`.sherpa/` outside `cache/` and `runs/`); a read `gc.plan` says what it would remove; stream run logs; compact operation logs at freeze; store walks as seed + checksum where deterministic (only with a replay proof).
- **Acceptance:** tests (including "committed records untouched"); `workspace.state` heap with 97 MB of logs bounded.
- **IDE impact:** new command/method; the IDE may suggest `gc` when `gc.plan` exceeds a threshold. Queue RQ. **Decision:** OD-19.

#### S6-05 Protocol robustness and a `flow` event
- **Traces:** S-15; IDE plan follow-up candidates 1 (no `flow` event) and 6 (generated code not in events).
- **Fix:** drop/coalesce `log` and `progress` events past a per-subscriber queue threshold of the Rust server (the TypeScript design used Node's `writableLength`); monotonic `seq` on events and `rpc.since {seq}`; `generated/` and `native/` stamps behind a capability; a **`flow` event** `{id, phase, step, waiting?}` emitted whenever a flow's status changes (computed after each write), so clients need not call `flow.status` after every event.
- **Acceptance:** server tests for each.
- **IDE impact:** large and positive: the IDE drops its post-event `flow.status` reads and its own `generated/` watcher (or keeps it as a fallback). Queue RQ; capabilities `"events-seq"`, `"flow-event"`, `"watch-generated"`. **Decision:** none.

#### S6-06 Transcript growth in agent loops
- **Traces:** S-16.
- **Fix:** trim or summarise earlier tool results in `runner.loop`; measure tokens per turn in metrics. (No API key, OD-1: caching through the `anthropic` provider is not available; the trim is the lever.)
- **Acceptance:** scripted test: input tokens per turn bounded.
- **IDE impact:** progress shows tokens per turn (optional). **Decision:** OD-1.

#### S6-07 Incremental deterministic layers
- **Traces:** S-17.
- **Fix:** cache per-file parse/validate/check by content hash; invalidate dependents through the linker graph; per-file `ir.check {id}`.
- **Acceptance:** repeated `ir check` on an unchanged +25 project costs < 10% of the first.
- **IDE impact:** per-file check method; IDE debounce relaxes. Queue RQ.
- **S7 note (OD-25 move 1, approved; S6 is written in Rust, OD-29):** the Rust engine parses, validates and checks the whole sample in ≈ 25–35 ms (architecture spike H, stand-in workload). S7-R2 measures repeated `ir check` on a +25 project in Rust. If that already meets this acceptance, the cache is waived and only the per-file `ir.check {id}` method (a wire change, with its RQ-36) is built here. Otherwise the cache is built here, in Rust.

#### S6-08 IDs that do not collide across branches (GUIDs)
- **Traces:** S-3 (IDs), C-8 (reuse), N-4, N-9; OD-14, OD-24, OD-30.
- **Evidence:** `CH-n` max+1 on local disk (`backport/change.ts:220-222` and a second copy in `change/change.ts:165-168`); `D-nnn` likewise (`spec/decisions.ts:80`); `listChanges` accepts only `^CH-\d+\.yaml$` (`backport/change.ts:213`); run logs `runs/CH-n.jsonl`.
- **Fix (written in Rust, OD-29):**
  - one ID function: every change and decision record gets a GUID (UUIDv7, RFC 9562, lowercase hyphenated, `CH-<uuid>`, `D-<uuid>`);
  - every parser accepts only that form, and lists sort by `opened`;
  - every engine text that names a change shows its title beside the ID;
  - under `SHERPA_SEED` the random bits come from the portable seeded generator of S7-R0-04.

  **No support for the old `CH-n`/`D-nnn` forms (OD-30):** the sample's and fixtures' records are re-identified once in this item by a throwaway script, together with references to them (run-log names, decision references). The ULID short codes of the first version of this plan are dropped (N-9: a 6-character prefix collides within ≈ 17.5 minutes).
- **Acceptance:** tests: two branches each create a change and merge without collision; a `CH-1`-style ID is refused as malformed; the sample and fixtures contain no old-form ID.
- **IDE impact:** yes: the IDE must not parse IDs numerically and shows titles beside IDs (check `ide-core`). Queue RQ (RQ-37).

#### S6-09 Redaction says where
- **Traces:** S report redaction note.
- **Fix (OD-19):** exit 5 carries `leaks: [{kind, location}]` (check it is already there); a per-project allowlist of public e-mail addresses (`redaction.allow` in `.sherpa/config.yaml`, e.g. a support address) that the redactor lets through.
- **IDE impact:** show the `leaks` field with locations. Queue RQ.

#### S6-10 Drain the IDE's engine follow-ups
- **Traces:** `docs/ide/followups.md` (every `F-nn` the IDE session wrote); IDE plan §11 candidates (rename dry run and derived names, a structure projection of an IR, a project-level place for storyboard positions, a method that serves the engine's bytes of an edited generated file, the reserved `change` parameter so one server serves a worktree, the `diff` parameter's documentation, an installable `sherpa` command).
- **Fix:** triage each entry: done by an S item above (mark it), engine change now (one work item each, same template), or a decision for the owner (add to §9). Do not implement an IDE request that conflicts with an engine invariant (e.g. the IDE writing project files). Entries that the Rust rewrite closes by itself are marked "S7" with the item: **F-10** (S7-R0-02 tool recordings), **F-11** (S7-R0-10 version), **F-12** (no `tsx` launcher once Node is gone), **F-25** (start-up, re-measured at S7-R8 and in Stream I), **F-26** (the IDE app carries the engine binary, RQ-40); F-05/Q-11 (polling watcher CPU) is re-measured at S7-R8.
- **S7 note (OD-25 move 4, approved; in Rust, OD-29):** this item also adds `sherpa --version` and `engine.version` as the commit the binary was built from, for diagnostics. There is no release numbering and no compatibility meaning (OD-30). It closes F-11 (RQ-42). The TypeScript oracle keeps `0.0.0`, which the differential ignores (N5).
- **Acceptance:** every `F-nn` has a status line in the S6 report.
- **IDE impact:** by construction. **Decision:** per entry.

**S6 exit = Stream S closed:** all items of S0, S1, S2, S7, S3, S4, S5 and S6 done or explicitly waived by the owner; every queue entry of §12 exists for every IDE-visible change; final engine report `docs/followup/reports/S-final.md` (the Rust engine as built, the Node removal steps (a) and (b) done); stop for the owner, who merges `sherpa/followup` into `develop` (OD-17) before Stream I.

### 5.9 Deferred follow-ups (not executed by this plan)

Recorded so nothing is lost; each needs a new owner go-ahead.

#### DF-1 Line endings and paths (Windows/Linux)
- **Traces:** S-10 (old S0-13).
- **Evidence:** no `.gitattributes`; a CRLF generated file is `edited` for `drift` and `wouldWrite` for `replay` (measured); `handEdited` compares `sha256(text)` (`ir/operations.ts:120-125`); POSIX assumptions such as `g2.ts:518`, `result.ts:290`, `eval/run.ts:243`, `sh -c` in `questions.ts:261`, `hand/hand.ts:334`.
- **Fix when taken up:** `.gitattributes` that leaves the sample's bytes and hashes unchanged; repo-relative paths through one `path.posix` helper; notify commands spawned with an argument vector.

#### DF-2 Windows and Linux as supported platforms
- **Traces:** S-10, OD-13, IDE plan D5.
- **Fix when taken up:** a Windows CI job (OpenSSH ≥ 8 only if `signing: ssh` is used), Linux promoted from "portability signal" to supported, the IDE's Windows/Linux builds and live suites.

#### DF-3 Hardware-backed keys
- **Traces:** `docs/followups.md` (Secure Enclave behind Touch ID), S-8.
- **Fix when taken up:** documented support for `sk-ssh-ed25519` / Secure-Enclave keys for projects that choose `signing: ssh` (P-D).

#### DF-4 Spend caps
- Decided after S5-07 (OD-11); implementation then is a small change to S1-16's optional caps.

---
## 6. Stream I: the IDE

Starts **immediately after Stream S is closed** (S6 exit, the last wave in the order of OD-29; the owner's merge of `sherpa/followup`; his go-ahead). **Amended (OD-33):** Stream S closes for Stream I at the end of the S3–S6 **build** part (§5.4a); the measure part follows Stream I. The position of Stream I is unchanged. Branch `ide/followup` (§0.3). **The engine Stream I aligns with is the Rust `sherpa` binary**: S7 proved it equal to the TypeScript engine at `ts-oracle`, and S3–S6 then extended it in Rust. It is a native binary built by `cargo` from the repository's root workspace, and needs no Node anywhere: the pack scripts left with S5-08. By then the IDE has also done **I10 "Design alignment"** on `ide/main` (`docs/ide/design-alignment.md`: presentation only, `ide-ui` and read-only view-model fields; its report `docs/ide/reports/I10.md` and captures in `docs/ide/reports/I10/`); Stream I builds on that interface and must not undo it. The IDE plan's rules (`docs/ide/plan.md` §0.2, §3, §10) still hold, with one change: "IDE only, do not change the engine" now means "do not change the engine **in Stream I**"; an engine gap found in Stream I becomes a new `docs/ide/followups.md` entry and a Stream S item for a later round.

### 6.1 Meanwhile: the IDE is not used before Stream I (OD-16)

The team does not use the IDE until Stream I is done; there is no interim IDE patch. During Stream S:
- the IDE branch is left as it is (no commits to it, and it is not built or run: OD-31); the I10 design-alignment work, if the owner runs it on `ide/main` meanwhile, is the IDE session's, not this plan's;
- during S7 the engine's Cargo workspace at the repository root excludes `ide/` (OD-20); nothing under `ide/` changes, and the Rust engine's `rpc.describe` is equal as data to the TypeScript one, so S7 itself does not change the protocol's functionality. S3–S6 then change the wire in Rust (new fields, methods, events); each change is queued in §12 by its item;
- the protocol changes as the items need (§2.1-15, OD-30), so the existing IDE stops working against the changed engine. That is expected and not guarded against: nobody uses the IDE meanwhile, and it is re-aligned once, last;
- every IDE-visible engine change is recorded in the queue (§12), so Stream I starts from a complete list.

The guards the audits proposed for an IDE driving the **old** engine (Appendix A, column "IDE today / Stream I") are therefore not built; Stream I either makes them unnecessary (the engine fixed the flaw) or turns them into ordinary IDE behaviour (I-3).

### 6.2 Phases

#### I-0 Intake
- Merge per §0.3 (the merge brings the I10 commits of `ide/main` and the Rust engine of `develop`; resolve conflicts in favour of I10's presentation and the engine's files). Build the engine with `cargo build --release -p sherpa-cli` at the root, then the IDE in `ide/`.
- Run the IDE's suites against the **Rust binary** on a machine account **without Node** on `PATH`: before RQ-39, discovery is expected to refuse ("Node was not found") unless the Rust `sherpa` is on the login-shell `PATH` (the `Path` rule) or named by the setting; record which. Regenerate the IDE's `rpc.describe` snapshot from the Rust engine. It differs from the snapshot compared at S7-R8 only by the S3–S6 changes the queue lists; any other difference is an engine defect, filed, not absorbed.
- Read §12 top to bottom; map each `RQ-nn` to IDE code (crate, file, test). Add any IDE-visible engine change that has no queue entry as a new `RQ-nn`.
- Record the I10 state: which I10 acceptance items (captures, budget, accessibility) were met on `ide/main`, so I-3/I-4 can re-run them after the re-alignment.
- Report: the map, the failures, the order you will drain the queue in (infrastructure first, below). **Stop** only if the IDE does not build.

#### I-1 Re-state the IDE's contract and scope
Update `docs/ide/plan.md` and the IDE's own docs to the engine as it is after Stream S and to the owner's decisions, each change citing the RQ, S item or OD:
- **The engine is a native binary; no Node** (S7, RQ-39, RQ-40): §7.1 (D6, discovery) becomes: the person's setting → `sherpa` **bundled in the app** (`sherpa IDE.app/Contents/MacOS/sherpa`, signed with the app) → `<repo>/target/release/sherpa` (development, when the IDE runs from the repository) → `sherpa` on the login-shell `PATH`. No Node ≥ 22 requirement, no `npx`/`tsx`, no `dist/` staleness rule. F-12 (orphaned `tsx` children) and the one-process `--import` workaround become obsolete (the process-group stop stays: it is right for any child). `ide/README.md`'s install shrinks to building or downloading the app (F-26).
- **Start-up budget** (Q-9, F-25): plan §8.1's first-open figure is re-measured against the Rust engine (RQ-41); the I9 ordering (state first, then `drift.check`) stays unless the measurement shows it no longer helps. Q-9 is closed by the measurement, not waived. Q-11 (idle CPU of `--watch 2`) is re-measured with the Rust watcher.
- **Protocol bindings** (OD-21, RQ-45): if the owner chose the shared crate, the IDE depends on the engine's `sherpa-protocol` (typed params and results) instead of generating `methods.rs` from `fixtures/rpc-describe.json`; the `rpc.describe` snapshot and its test stay as a mechanical check that the IDE's bindings match the engine it ships with (OD-30: no version-skew handling). IDE decision 0001's toolkit choice is unaffected.
- **Tests** (RQ-43): `FakeEngine` stays for protocol-level and failure-injection tests; live proofs of flows A and B to `done` move to the real engine with `SHERPA_TOOLS` and recordings (supersedes IDE decision 0004's FakeEngine-only proofs).
- **v1 is macOS-only** (OD-13): D5 and every three-platform requirement (CI matrix, I0 Windows probe, packaging for Linux/Windows) become deferred follow-ups (DF-2); the IDE's CI keeps macOS (a Linux build may stay as a portability signal if cheap).
- **One green light** (P-A): the flow model (§4 of the IDE plan: "three signatures at most") becomes "answers during iteration, one green light"; the packet card becomes the green-light drawer (S2-04's content); G3 is shown as program verdicts. I10's approval drawer is the starting point (keep its layout; change its content).
- **No roles, optional signatures** (P-C, P-D): remove "People and roles", "whether its role suffices", the approvers-file gate on signing and the simulated-signer advice; the key setting matters only for projects with `signing: ssh`.
- **Resumable** (P-B): after an engine crash or restart, offer Resume.
- Rules 3.5 (read `flow.status` after every event), 3.7 (restage fallback), 3.10 (reads never block) and §5.3 (stall detection) rewritten to the fixed engine (`flow` event, persisted packets, reads off the event loop, intent stall answered by a question).
- §11 candidates done by S6-10 marked.
Record IDE decisions in `docs/ide/decisions/` (next free number there): at least one for the Node-free discovery and bundling, and one for the protocol crate if OD-21 is yes.

#### I-2 Drain the re-alignment queue
**Order: infrastructure first**, so every later entry is tested live against the Rust engine:
1. RQ-48 (workspace unification, if OD-20 chose it), then RQ-45 (shared protocol crate, if OD-21 chose it);
2. RQ-39 (discovery without Node), RQ-43 (testkit: `SHERPA_ENGINE`, `SHERPA_TOOLS`, live flows), RQ-44 (IDE CI builds the engine with cargo);
3. RQ-40 (bundle and sign the engine in `cargo xtask package`), RQ-42 (show the version), RQ-41 (re-measure the budget), RQ-46 (docs), RQ-47 (texts, list order, idle CPU);
4. then RQ-01…RQ-38 in order.
One commit per `RQ-nn` (or a coherent group): adopt the new method/field/act, refresh fixtures and recorded sessions, add or update the test in the entry's "Acceptance". No capability flags are asserted (OD-30, §2.3). Remove the code paths written for the 1.x engine (roles, several signatures, restage workarounds) and for the Node engine (`check_node`, `NoNode`, `OldNode`, `file_url`, `RepositoryBuild`, `RepositorySources`, `stale`/`newest`) instead of keeping them behind flags: the IDE supports only the protocol as it is at S6 exit, and only the native engine (OD-30). Changes to screens stay within I10's visual language (`docs/ide/design-alignment.md` §5–§6). Mark the entry `done in <commit>` in §12.

#### I-3 Fix the IDE's own flaws
Independently of the queue, check and fix each item below in the IDE code. For each: where it is in `ide-core`/`ide-ui`, the test that proves it, done/not needed.
1. Refresh: event-driven (`flow` event, `seq` + `rpc.since` on reconnect), no polling loop, debounced tree refresh (C-4, S-1, S-2, S-15).
2. One write at a time per project from the IDE; show "another process is writing" (S1-04).
3. The green-light drawer: S2-04's sections, clarified items with provenance, "what no judge read", scroll-to-end before the button, no bare counts; no button while `waiting` says why the green light is not yet proposed (P-A, P-E).
4. Questions from judges (S2-02, S2-03, S2-07) in the inbox grouped by subject, with evidence, proposed answer, and the cross-platform proposal card (P-G).
5. Failures after the green light shown as questions, never as "partially applied" (S1-02, S2-05).
6. Resume after an engine crash or an IDE restart, for every phase (P-B).
7. Flow-B snapshot kept only as the diff base (IDE follow-up 5); no client-side "protection" of files (S1-05).
8. `parked` flows shown with Resume and the warning when another flow touches the IR (S1-14).
9. Cumulative cost on the flow panel (S1-16); `gc` suggestion over a threshold (S6-04).
10. No numeric parsing of `CH-…`/`D-…`; titles beside IDs everywhere (S6-08, OD-14); IDs of the length OD-24 chose fit the tree and the drawer.
11. Worktree flows: show the main-tree stub; open the second server from it (S1-10).
12. Redaction refusals show `leaks` with locations (S6-09).
13. The harness uses `--now` and prepares copies with `Q-1` handled (S0-15).
14. Signing UI only for `signing: ssh` projects, with the key path always explicit (P-D).
15. The IDE's own diff writer has no EOF phantom line (C-16 analogue).
16. **First run without Node:** on a macOS account with no Node installed, the packaged app opens the sample with its bundled engine; the status bar names the discovery rule ("bundled", "repository build", "PATH", "setting"); a missing or non-executable engine shows one actionable message (RQ-39, RQ-40).
17. **The bundled engine is the app's:** `codesign --verify --strict --deep` passes on the package; the engine runs with the app's hardened runtime; the IDE logs and shows the engine's version (RQ-40, RQ-42); no version-skew warning (OD-30).
18. **Engine stop:** the process-group stop of I1 still leaves no orphan with the native engine (kill test kept; F-12 closed).
19. *(dropped by OD-30: no legacy projects to support; packs and hooks are simply current.)*

#### I-4 IDE self-audit
A fresh, adversarial pass over the IDE, in the spirit of the three engine audits:
- Re-run the IDE plan's negative tests and call-log assertions against the final (Rust) engine; add call-log assertions that the IDE never sends an act for a person without a click, and never calls a 1.x-only method.
- File-write audit over every scenario (the IDE writes no project file outside the allowed set; the new engine folders `packets/`, `before-apply/`, `verdicts/`, `apply.journal` are engine-written only).
- Look for IDE analogues of the engine findings: a read that mutates IDE state destructively; a stale-hash dead end in the IDE's own state machine; lost unsaved buffers on engine restart (P-B for the IDE); numeric ID parsing; unbounded client-side event queues.
- `git grep -nE 'node|npx|tsx|dist/cli|node_modules'` under `ide/` (outside history and the copier's skip list) finds no engine-discovery leftover.
- Check the performance budget (IDE plan §8.1; RQ-41's new baseline) and the accessibility pass again with the new screens on macOS; **re-run I10's acceptance** (captures at 1440×900 in both themes for every view listed in `design-alignment.md` §6, `cargo xtask package`, `cargo xtask budget 3`, the accessibility-tree reading) and report the deltas against `docs/ide/reports/I10.md`.
- Write findings as `IA-nn` in `docs/ide/reports/self-audit.md`, fix what is IDE-side, file engine gaps in `docs/ide/followups.md`.

#### I-5 Final report and stop
`docs/ide/reports/followup.md`: the queue fully drained (or each remaining entry waived by the owner), the I-3 checklist, the self-audit, the IDE plan's "Done" criteria re-checked for macOS; F-10, F-11, F-12, F-25 and F-26 closed (or what remains of each); Q-9 and Q-11 answered by measurement; the packaged app with its bundled engine installed and run on a Node-free account. Stop.

### 6.3 After Stream I: CR-1 and Stream I-2 (queued, owner 2026-12-16)

The interview change request `docs/followup/proposals/CR-1-interview-phases.md` (CR1-01…CR1-10, ≈ 29.5 session-days after the reconciliation of its §11.1) runs as a wave **after Stream I** (OQ-1) and after the S3–S6 measure part (OD-33: it builds on S5-01 and S6-06), written in Rust. A short **Stream I-2** follows it and aligns the IDE once more (RQ-52…RQ-56, ≈ 3–5 IDE session-days). CR-1 builds on S4-08 (sampled G1 verdicts), S4-12 (tiers), S5-04 (the trace matrix) and S6-06 (transcript trimming); its blind interview cases are commissioned with S5-01.

---

## 7. Testing and CI

- Engine, in the order of OD-29:
  - **S0–S2 and R0:** `npm run typecheck && npm test` and the CI commands of `CLAUDE.md` stay green after every commit; the audit tests (`test/audit/`, after S0-02) and the kill-mid-step tests (S1-00) run in CI.
  - **S7:** on `sherpa/rust` the Rust suite and the differential too.
  - **S3–S6:** after S7-R9, the engine's commands are `cargo xtask ci`. The audit tests run as `tests/audit/correctness.rs` and the kill-mid-step tests as `tests/resume/`.

  New tests per item as listed (S3–S6 tests are born in Rust). No test calls a real model or needs a real key.
- Benchmarks (S0-07 in TypeScript; S0-08 at S7-R8 and S6-x in Rust, with `cargo xtask synth`) run on synthetic projects built by a script with no model (copies of the sample's feature as drafts, or frozen copies with valid hashes); assert bounded `Workspace.load` counts and generous wall-time bounds, not exact timings.
- A read-purity test (S1-03) covers every `reads: true` method in `rpc.ts` (in Rust: in the `sherpa-protocol` table, so S3–S6 methods are covered as they are added) with fixture params.
- A "one approval per flow" test (S2-01) covers every flow entry.
- Platforms (OD-13): macOS job is the reference and blocking; the existing Ubuntu job stays as a portability signal; no Windows job (DF-2).
- **Wave S7:** while both engines exist, the TypeScript suite stays green at `ts-oracle` (the oracle job) and the Rust suite runs with `cargo nextest`; the differential harness runs per PR (fast suite) and nightly (full); the parity ledger is checked by `cargo xtask parity`; the jobs are listed in §5.4 "S7 CI". After the cutover the engine's checks are `cargo xtask ci` (fmt, clippy `-D warnings`, nextest, deny, parity, sample checks, clean-clone replay, generated-doc checks), on macOS (reference) and Ubuntu (signal), with no Node installed. Rust tests follow the same rules: no real model, no real key, no real `claude` CLI (a fake `claude` on `PATH` in R6), no real Xcode or Gradle except the owner's shadow runs.
- IDE (Stream I): the IDE plan's §10 on macOS, plus the new call-log and capability tests; the live suite against the final (Rust) engine with `SHERPA_RECORDING`, `SHERPA_TOOLS` and `--now`; the IDE's CI builds the engine with cargo (RQ-44).

---

## 8. The model and effort tuning programme

### 8.1 Facts and accounting

- Haiku 5.5, Sonnet 5.5, Opus 5.5 and Fable 5.2 accept effort `low | medium | high | xhigh | max`; manual thinking budgets are not accepted on these models (effort steers adaptive thinking); at `high` and above `max_tokens` is a hard limit that includes thinking. Source: the judges audit's FROM-DOCS section (Claude Platform docs: models, pricing, effort; Claude Code CLI reference). **Re-check against current docs before relying on them.**
- `claude -p` (the `claude-code` provider) supports `--model` and `--effort` up to `max` but has no temperature, seed, batch or cache control. sherpa caps effort at `high` until S0-05.
- **Accounting (OD-1).** All experiments run on the owner's subscription through `claude-code`, until the subscription limit is reached or the task ends; no API key, no batch, no per-experiment approval. Dollar figures are **notional**, computed at the prices in `examples/notes/.sherpa/config.yaml` (Opus 4/20, Sonnet 2/10, Haiku 0.1/0.5, Fable 8/40 per million tokens); they measure relative cost and subscription use, not an invoice. Record each run's notional cost, calls, wall time and rate-limit waits. When the limit is reached: stop, report what ran, and wait for the owner.
- Estimates below scale run 3 ($18.69 notional for 180 file-readings: verifier ≈ $0.015, probe ≈ $0.029, reviewer ≈ $0.50 per port reading) with the judges audit's assumed ratios (low→medium ×2.5, medium→high ×1.7, high→xhigh ×1.7; Sonnet 20×, Opus 40×, Fable 80× Haiku per token). E1 measures the real ratios; re-estimate later experiments from E1 and say so in their pre-registration. Expect wall time to dominate: sequential calls at ~4 s each until S6-01.
- **Per tier (P-F).** Every experiment reports per model and per tier (after S4-12; before it, today's models are labelled with the tier they would have: Haiku low, Sonnet balanced, Opus/Fable top).

### 8.2 G0 re-acceptance (N-5)

`fingerprint()` (`src/core/eval/run.ts:74-87`) covers `schemas` for **all** roles (`SHARED`, `:124`), plus prompts, profiles (and project profiles after S0-19), cases, rules, packs and each role's model/effort (and tier mapping after S4-12). Any change to these blocks real runs of the affected roles until G0 is re-run and accepted. Under P-D acceptance is a recorded act; you perform it **on copies**, never on `examples/notes`. So:
- **Batch schema changes** of S0 (S0-04, S0-05, S0-19) and accept G0 once before E1.
- Each arm that changes a role's model, effort or tier needs that role's G0 cases to pass on the arm's configuration before its numbers count (0076).
- Expect 4–6 accepts over the programme (≈ $12–18 notional).

### 8.3 Pre-registration and G0 honesty (rules, not advice)

1. **Pre-register** each experiment in `docs/followup/prereg/E<n>.md`, committed **before** the run: question; configuration (role group fingerprints, tiers, models, effort, samples, aggregation); files and splits (counts only for held-out); readings; primary metric and threshold; the decision each outcome produces; a notional budget cap and the stop rule (abort when spend reaches the cap, errors exceed 5%, or the subscription limit is hit). Deviations are reported, never silently applied.
2. **Tune only on tuning + sound files (T+S).** Held-out cases appear only in E9, scored by the blind runner (OD-2).
3. **After E9 the held-out set counts as used** and is rotated: the blind agent writes a new one before any later confirmatory claim (OD-2).
4. **Report per-reading recall and false blocks (and, under P-A, false questions) with Wilson 95% intervals**, per kind and per tier; never a bare count.
5. **Do not ask the person less, or block more, before false questions and false blocks are measured on independent sound files** (count by file, not variant; J-12).
6. **Never read, quote, list or classify held-out cases**; report them as counts.
7. **The evaluator is independent** (P-E): never tune the evaluator's prompt on the same runs that tune the writer, and never give it the iteration history.
8. **Production placement:** keep the high-risk reviewer out of per-reading loops; run it once per near-final hash (J-11).

### 8.4 The experiments

| # | What (judge × model/tier × effort × N × rule) | Notional cost | Preconditions | Decision it produces | Order |
|---|---|---|---|---|---|
| E0 | No model: S0-03 records, S0-04 reasons, S0-05 knobs, S0-06 reviewer cases | $0 | — | enables all below | 1 |
| E1 | Full-capture replicate of today's config (V Haiku low, P Haiku medium, R Fable high), 5 readings (R 3 on port files), T+S, on a copy with the 0165 freeze applied | ≈ $23 (+ G0 ≈ $3) | S0 done; suite access (OD-2); copy prepared (OD-4) | real per-reading recall/FB with CIs; k-of-n curves; which classes carry the seen-not-found cases | 2 |
| E2 | Question load and value of routing (S2-02), offline on E1 records | $0 | E1 | which former advisory classes are always asked; thresholds for S2-02 | 3 |
| E3 | Verifier Haiku low vs medium vs high vs xhigh, N=3, 2-of-3 vs any | ≈ $27 | E2; S0-05 | verifier tier/model/effort | 4 |
| E4 | Blind-scenario judge: scenario writer Sonnet high (balanced) then Opus high (top), K=3, ≥ 2/3 at same element | ≈ $4 / $16 | S4-01 built; G0 case | adopt S4-01 or not; which tier | 5 |
| E5 | Intent judge Sonnet 5.5 high vs Opus 5.5 high, N=1 then 3, program-checked quotes | ≈ $27 / $47 | S4-02 built; G0 case | adopt S4-02 or not; which tier | 6 |
| E6 | Probe Haiku medium → high → xhigh → Sonnet 5.5 medium; any-of-4 vs 2-of-4 as a measure only (0160) | ≈ $7 / $11 / $55–70 | E2; Sonnet only if Haiku plateaus | probe tier/model/effort | 7 |
| E7 | Reviewer arms Fable high vs Opus 5.5 high vs Sonnet 5.5 high vs Haiku xhigh on port files + ≥ 10 layer-1-clean risk cases | ≈ $38 | S0-06; S4-07 | **rule fixed (OD-12):** Opus 5.5 high if not worse beyond the CI; advisory (questions) if no arm beats the probe; Fable only if uniquely better | 8 |
| E8 | Self-consistency on winners, N=5, any / 2-of-5 / 3-of-5, threshold on T+S | +$15–30 | E3–E7 | production aggregation rule and N | 9 |
| E10 | **Independent evaluator calibration** (S4-11): evaluator at top and balanced tiers (and another provider if configured, 0040), clean context, on T+S; agreement with seeded defects and sound files | ≈ $20–45 | S4-11 built; G0 case | evaluator tier/model; its thresholds for `greenLightReady` (S2-06) | 10 |
| E9 | Confirmatory run, frozen config and rules, whole grown suite incl. held-out (blind runner) | ≈ $35 today; ≈ $110–130 at ~150 defects | S5-01, S5-02, E10, pre-registration | the criterion of P-E, once (LCB95 ≥ 0.85 on ≥ 120 defects; false-block bound on ≥ 30 independent sound files); then S5-06 | last |

**Notional total:** ≈ $180–235 for E1–E10 at today's suite size, plus ≈ $12–18 of G0 accepts, plus ≈ $20–30 to write suite cases, plus E9 at the grown size (≈ $110–130). All on the subscription (OD-1); expect the limit, not the dollars, to be the constraint: plan the order so that the most informative runs (E1, E2, E4, E10) come first.

**Why this order:** E2 is free and tunes S2-02's question load; E4/E5 attack defect kinds no capacity increase can reach (J-8); the probe is already the best judge, so Sonnet on it is the most expensive arm with the least certain gain; capacity (E3, E6, E7) comes after routing; aggregation (E8) after the winners; the evaluator (E10) before the confirmatory run, since E9 measures the criterion the evaluator applies; E9 once.

### 8.5 Wave S7 and the subscription

S7 calls **no model**: every proof uses recordings, tool recordings, the call capture and a fake `claude`; it spends nothing. G0 is accepted on the Rust engine at S3-01, as S3 planned already (OD-30: prompts may differ in embedded formatting, so a TypeScript acceptance is not carried over). What S7 costs is **session time** on the subscription: ≈ 47–60 Opus session-days (§5.4 "Effort"; OD-27 as amended by OD-30), with a re-plan trigger at the R5 stop. **A session-day is a unit of agent work, not a calendar day**; this plan makes no calendar-time claim. If the subscription limit is reached during S7, stop at the end of the current commit, report, and wait (OD-1), as for experiments.

**Order and money (OD-29).** Every model-spending experiment of §8.4 (E1–E10, the G0 re-accepts they need, S5-01's suite writing, S5-07's cost runs, S5-08's freeze) now runs **after** S7, on the Rust engine. The notional amounts of §8.4 do not change; only their position in the sequence does. S0, S1, S2 and S7 make no model call, so the first model spend after the §0 reply is S3-01's G0 acceptance on the Rust engine.

---

## 9. Decisions of the owner (answered 2026-12-14)

All 19 decisions were answered by the owner on 2026-12-14, together with seven principles (P-A…P-G, §2.1). The first decision file you write records them (§0.2-7). The Rust rewrite added ten more decisions, OD-20…OD-29, all answered on 2026-12-14, at the end of this section. OD-29 changed the order of the waves. Each entry keeps the question in one line, the options that were on the table, the answer, and what it does to this plan. Where an answer created a tension, the "Note" line says what to watch.

### OD-1 Budget and provider for the experiments
- **Question:** which provider and budget for E1–E10, G0 re-accepts and suite writing. Options were: `claude-code` only; an API key with batch; approve E0–E2 only.
- **Owner answer (2026-12-14):** use the owner's subscription (`claude-code`) for all experiments needed to improve sherpa, until the subscription limit is reached or the task ends. No API key, no batch, no per-experiment approval for these measurement/improvement experiments. Tests still never call real models; record spend in reports.
- **Plan effect:** §2.1-10, §8 (notional costs), §11; S6-06 without caching.

### OD-2 The seeded suite
- **Question:** where the suite lives, how big it grows, who writes held-out cases.
- **Owner answer (2026-12-14):** the suite stays outside the repository; grow to ~150 defects (~75 tuning, ~75 held-out, the held-out set rotated after each confirmatory exam) and ≥ 30 independent sound files; held-out written by a blind agent; the owner or a named person writes ~10 domain cases.
- **Plan effect:** §0.2-8 (ask for access), S5-01, §8.3.
- **Note:** the session needs a path to the tuning + sound part and a blind runner for held-out scoring; ask in the §0.4 reply.

### OD-3 What a person approves (the 11 December rule)
- **Question:** one signature with a digest; acknowledgements plus sub-signatures plus a cap; or per-element approval.
- **Owner answer (2026-12-14):** P-A: a single human green light at the spec→code boundary, proposed only after human-in-the-loop iteration makes the spec high-confidence; findings become questions during iteration; after the green light only program gates; failures return to iteration; the packet shows what was clarified and where each choice came from.
- **Plan effect:** wave S2 rewritten (S2-01…S2-08); acknowledgement, sub-signature and cap items dropped; protocol changes as needed (OD-30).
- **Note:** P-A removes the brief (G1), Behavior and intent signatures and G3 human approvals as approvals: they become recorded answers and program verdicts (S2-01, S2-05). Release (G5) is outside the flows and keeps its own act (§11 of `docs/sherpa.md`); confirm with the owner if he wants G5 folded in too.

### OD-4 The sample
- **Question:** freeze first with real keys; measure on a copy with the freeze applied; or measure on today's sample.
- **Owner answer (2026-12-14):** measure on a copy with the approved freeze (0165) applied; answer or reopen `Q-1` now (it parks the sample from 2026-12-24 under the real clock); freeze the real sample later (with P-D no keys are needed); add `--now` to `serve` for tests.
- **Plan effect:** S0-15 (first item), S3-01, S5-08.
- **Note:** recording `Q-1`'s answer on the real sample needs a key and an approvers file until S1-17 lands; S0-15 explains the sequence.

### OD-5 `flow.status`
- **Owner answer (2026-12-14):** a pure read.
- **Plan effect:** S1-03.

### OD-6 Roles on a Result
- **Question:** refuse, co-sign, or widen roles when a Result needs roles its signer lacks.
- **Owner answer (2026-12-14):** P-C: no roles. Anyone with repository access can perform any operation; correctness is judged by source-control admins (git review).
- **Plan effect:** S1-01 (remove roles), S1-02 (no partial apply), audit tests C-1a/C-1b rewritten (Appendix C).

### OD-7 Routing seen-but-not-blocked findings
- **Owner answer (2026-12-14):** route them to the person, as questions during the iteration of P-A.
- **Plan effect:** S2-02, S2-03; E2 tunes the question load.

### OD-8 Persist packet text
- **Owner answer (2026-12-14):** persist text and object per hash under `.sherpa/changes/<id>/packets/`, committed, with a read method.
- **Plan effect:** S1-12.

### OD-9 The stalled intent flow
- **Owner answer (2026-12-14):** when the intent is not distinguishable, go back to the person with a question; a new round within the round limit; then an exception packet.
- **Plan effect:** S1-11 (and S2-07 before the exception).

### OD-10 Default key and separation of duties
- **Owner answer (2026-12-14):** P-D: signatures optional; an approval is a recorded act bound to the packet hash, stored in the change record and committed; identity from git (author, optionally signed commits); SSH signing an opt-in project option; no silent default key. Limit accepted: nothing technically stops an agent from recording a green light; the defence is git review.
- **Plan effect:** S1-17; the "real keys" blocker of the sample freeze disappears; DF-3 for hardware keys.

### OD-11 Default spend cap
- **Owner answer (2026-12-14):** no default cap for now. Measure costs on real app cases first, then decide caps; keep cumulative cost reporting and visibility.
- **Plan effect:** S1-16 rewritten (visibility, optional caps), S5-07 (measure), DF-4.

### OD-12 The high-risk reviewer
- **Owner answer (2026-12-14):** fix E7's rule now: Opus 5.5 high if not worse beyond the confidence interval; advisory if no arm beats the probe; Fable only if uniquely better. Plus P-F model tiers.
- **Plan effect:** S4-10, §8.4 E7, S4-12.

### OD-13 Platforms
- **Owner answer (2026-12-14):** for now engine and IDE are supported on macOS only; Windows and Linux are follow-ups. Add macOS CI as the reference; keep the existing Ubuntu job as-is (a cheap portability signal, suggested by the lead pass). Move CRLF/path/Windows items to deferred follow-ups. Restate IDE v1 as macOS-only in Stream I.
- **Plan effect:** S0-14, §5.9 (DF-1, DF-2), I-1.

### OD-14 ID scheme
- **Owner answer (2026-12-14):** *(format superseded by OD-24: GUID, UUIDv7)* new change and decision records get collision-free IDs; old IDs stay valid; the UI always shows the title beside the ID.
- **Amended by OD-30:** old IDs do not stay valid; S6-08 re-identifies the sample's and fixtures' records once.
- **Plan effect:** S6-08, I-3 item 10.

### OD-15 `close` and `park`
- **Owner answer (2026-12-14):** `close` reverts the draft; `park` becomes a real `parked` state that keeps the draft reserved, is resumable, and warns when another flow touches that IR. Plus P-G: cross-platform resolution before any exception.
- **Plan effect:** S1-14, S2-07.

### OD-16 IDE use before Stream I
- **Owner answer (2026-12-14):** the team does not use the IDE before Stream I is done; no interim patch; Stream I starts right after Stream S closes.
- **Plan effect:** §6.1, §2.2 (queue only during Stream S).

### OD-17 Merge cadence
- **Owner answer (2026-12-14):** one merge at the end: the owner merges `sherpa/followup` into `develop` once, after Stream S; the session never merges or pushes. Stream I's branch is cut after that merge (preferred), or from `sherpa/followup` if the owner asks to start earlier.
- **Plan effect:** §0.3, S6 exit (Stream S ends with S6, the last wave in the order of OD-29).

### OD-18 The criterion and the policy
- **Owner answer (2026-12-14):** P-E: the policy never approves; it becomes the measurable high-confidence criterion that decides when sherpa proposes the green light, evaluated by a model-agnostic, unbiased evaluator (a model that did not write or refine the spec, clean context, no iteration history; sees only brief, IRs and the programs' evidence; where possible a different tier or provider). Criterion: LCB95 ≥ 0.85 on ≥ 120 defects plus a false-block bound on ≥ 30 independent sound files; until met, propose the green light conservatively.
- **Plan effect:** S2-06, S4-11, E10, S5-06.

### OD-19 Smaller choices
- **Owner answer (2026-12-14):** all defaults accepted: env vars override project settings only with an explicit `--allow-env` flag; high-risk review stays G2-only until E7 shows value; project profiles included in G0's fingerprint; packs bumped to 0.4.0 together with the next sample freeze; `sherpa gc` with defaults (cache 30 days / 2 GB, run logs 90 days; never touches committed records; the IDE may suggest it over a threshold); a per-project allowlist of public e-mail addresses for redaction.
- **Amended by OD-30:** "packs 0.4.0" is no longer a compatibility marker; the packs change with the S5-08 freeze, and their version moves only because unit keys contain it.
- **Plan effect:** S0-10, S4-07, S0-19, S5-08, S6-04, S6-09.

---

### Clarifications T1–T8 (answered 2026-12-14)
After the 19 decisions, eight points where they interact were put to the owner. Answers are in the summary table at the top (rows T1–T8). In short: one green light per attempt and G5 kept separate (T1); hand code to rewrite becomes a question back to iteration (T2); `Q-1` answered with the default "No, archived notes are not shown anywhere." (T3); the session never gives the real sample's green light, G0 accepts on copies only, old unsigned approvals not counted, L4 port-owner sign-off removed (T4); protocol 2.0.0 (T5; superseded by OD-30); a standing go-ahead for real-model runs, measurement/improvement experiments on copies only, recorded as a decision (T6); evaluator = another Claude tier in a clean context, external provider deferred to E10 (T7); suite logistics and external generation of new cases (T8, S5-01).

### Decisions on the Rust rewrite (OD-20…OD-29; added and answered 2026-12-14)

These come from Wave S7 (§5.4). Each gives the question, the options and their consequences, the lead architect's recommendation and the owner's answer. **OD-29 (the order) came after OD-20…OD-28 and amends the timing parts of OD-22, OD-25 and OD-28**; where an earlier answer and OD-29 differ, OD-29 wins, and the answer says so.

### OD-20 Workspace layout
- **Question:** where the Rust engine's crates live relative to the IDE's workspace (`ide/`, its own `Cargo.lock`, toolchain `1.100.1`, GPUI dependency tree).
- **Options:**
  - (a) **an engine workspace at the repository root during S7, with `exclude = ["ide"]`; Stream I then makes `ide/crates/*` members of it (RQ-48).** Consequences: no IDE file changes in Stream S (§6.1 holds); after Stream I there is one lockfile and one pin, so serde, tokio and tungstenite versions agree. The lead pass checked that a root workspace excluding `ide/` coexists with it, and that the IDE can depend on an engine crate by path before unification.
  - (b) one workspace including the IDE from the start of S7. Consequence: this edits `ide/` during Stream S, against §6.1, and puts GPUI in the engine's lockfile while the engine is being proven.
  - (c) two permanent workspaces (`engine/` and `ide/`). Consequence: two lockfiles that drift, and duplicated dependency tables.
- **Recommendation:** (a).
- **Owner answer (2026-12-14):** two complementary tools, sharing whatever can be shared. `sherpa` (engine + CLI) builds, installs and runs **alone**, with no IDE crate and no GPUI in its dependency tree. The IDE **depends on** `sherpa`: it uses its crates (first `sherpa-protocol`, OD-21) and cannot run without the engine binary (bundled in the app or found on PATH). Dependencies go one way only, IDE → engine, never the reverse. Layout: the engine workspace at the repo root excludes `ide/` during S7 (the IDE is untouched in Stream S). In Stream I the IDE switches to the engine crates by path, with `default-members` and the build split so that `cargo build` of the engine never compiles the IDE (RQ-48).

### OD-21 Shared `sherpa-protocol` crate
- **Question:** today the IDE generates `methods.rs` from a committed `rpc.describe` snapshot. The Rust engine declares its method table once, in a typed crate. Should the IDE use that crate?
- **Options:**
  - (a) **yes, from Stream I (RQ-45).** Consequences: an engine change that breaks the IDE stops compiling, which turns the owner's mandatory IDE-impact rule into a compile check; results become typed for the IDE. `rpc.describe` and the snapshot test stay, for version skew against an installed binary and for non-Rust clients. The cost is tighter coupling: one repository, one version line.
  - (b) keep the snapshot codegen. Consequences: two sources of truth and snapshot churn on every change; the IDE check stays manual.
- **Recommendation:** (a). It does not change S7 itself.
- **Owner answer (2026-12-14):** (a): from Stream I the IDE depends on the engine's typed `sherpa-protocol` crate; the `rpc.describe` snapshot test stays as a version-skew check for other clients (RQ-45).
- **Amended by OD-30:** the snapshot test stays only as a mechanical check that the bindings match the engine; there is no version-skew handling.

### OD-22 Pack scripts without Node
- **Question:** the packs run 12 `.mjs` scripts (488 lines) through `{node}`, which is the Node binary running the engine. Each project also keeps its own copy of the packs in `.sherpa/packs/`. Without Node, these break.
- **Options:**
  - (a) **a built-in `sherpa pack-tool <verb>` with a `{sherpa}` placeholder.** Consequences: written in TypeScript first, so both engines run identical packs; same output lines, produced by the engine's JSON writer; unit-testable. Packs bump to 0.4.0 (with S5-08) or 0.4.1 (in R0), with a G0 `packs` re-accept on a copy. A project pack that still names `{node}` is refused with advice to run `sherpa target add <t> --force`. Third-party packs may still run any program.
  - (b) rewrite the scripts as POSIX `sh` with `plutil`, `xcrun` and `shasum`. Consequences: no engine coupling, but JSON escaping and plist handling in shell are fragile, and they need their own tests on macOS only.
  - (c) keep `{node}` and look up a Node on `PATH`. Consequence: Node stays an optional runtime dependency, which contradicts "abandon Node".
- **Timing:** fold into S5-08 (recommended, see OD-25) or do it in R0.
- **Recommendation:** (a), folded into S5-08.
- **Owner answer (2026-12-14):** (a), timed in **S5-08**: a built-in `sherpa pack-tool` behind a `{sherpa}` placeholder, together with the packs 0.4.0 bump (one bump, one G0 re-accept, one regeneration of the sample's units). Legacy project packs that still name `{node}` are refused with advice to re-copy the packs.
- **Amended by OD-29 (same day):** S5-08 now runs after the rewrite, so `pack-tool` is written **directly in Rust** in S5-08 and is never written in TypeScript. Until then the Rust engine resolves `{node}` to `node` on `PATH` (R0-08 status, S7-R4). S5-08 is step (b) of the Node removal.
- **Amended by OD-30:** no legacy-pack refusal and no re-copy advice; the engine's packs and the sample's and fixtures' copies are simply changed; the pack version changes only because it is part of unit keys.

### OD-23 How G0 finds the engine's sample
- **Question:** G0 runs its cases on `ENGINE_ROOT/examples/notes` (324 files, 4.8 MB). A standalone binary has no repository beside it.
- **Options:**
  - (a) **embed the sample as a compressed archive, extracted to a temporary folder per G0 run, with `--engine-root <repo>` as a developer override.** Consequences: works from a packaged IDE or a `sherpa` on `PATH`; the fingerprint is computed over the embedded tree with the same algorithm, so it equals the repository's (R6 acceptance); the binary grows by about 1–2 MB (assumed, to be measured at R8).
  - (b) G0 only inside a repository checkout (`--engine-root` required). Consequence: a user project whose own packs or profiles changed could not re-accept G0 without cloning the engine.
- **Recommendation:** (a).
- **Owner answer (2026-12-14):** (a): the sample is embedded, compressed, in the `sherpa` binary and extracted to a temporary folder when G0 runs; `--engine-root <repo>` is the developer override.

### OD-24 ID format for new records (S6-08)
- **Question:** the example `CH-01JF8Q` is the first 6 characters of a ULID. They encode only the time, in ≈ 17.5-minute buckets (2^20 ms; computed by the lead pass, N-9). Any two records created within one bucket collide, on one machine or on two branches.
- **Options:**
  - (a) **10 time characters + 4 random (a 14-character body, e.g. `CH-01M9T3B6W0K7MZ`).** Millisecond time plus 20 random bits: a collision needs the same millisecond on two branches and then a 1-in-a-million draw.
  - (b) the full 26 characters. The standard form; the longest IDs on screen.
  - (c) 10 characters (time only). Collides when two branches create a record in the same millisecond, so it is not "collision-free".
- In every case titles stay beside IDs, and the generator is the portable seeded one (S7-R0-04).
- **Recommendation:** (a).
- **Owner answer (2026-12-14):** **GUIDs** (owner's choice, superseding the short ULID codes of OD-14). New change and decision records use a UUID as defined by RFC 9562: version 7, so IDs sort by creation time; lowercase hyphenated canonical form; the record prefix stays (`CH-0193c1f2-7c4e-7a1b-9d3e-4f5a6b7c8d9e`, `D-…`). Old `CH-n` / `D-nnn` stay valid. The UI always shows the title beside the ID and may show a short form (the first 8 hex digits) where space is tight; the full GUID stays in files, the protocol and the CLI. Under `SHERPA_SEED` the generator is seeded (R0-04), so both engines produce the same IDs.
- **Amended by OD-30:** old `CH-n`/`D-nnn` IDs are not supported; S6-08 re-identifies the sample and fixtures once.

### OD-25 Move S0–S6 items into or out of S7
- **Question:** S0–S6 are built in TypeScript and then ported. Some of that work is TypeScript-only mechanism, and some R0 work would cost less if done earlier. Should these be moved? This plan does not reorder anything until the owner answers.
- **Options (each separately):**
  - (1) defer **S0-08** (the `worker_threads` read pool) into S7-R8, and the cache of **S6-07** into S7-R2. This saves ≈ 3–4 TypeScript days. If the rewrite stops at R2, both must then be done in TypeScript after all.
  - (2) fold **R0-08** (pack scripts) and **R0-07** (no `localeCompare`) into **S5-08**. This avoids a second packs bump, a second G0 re-accept and a regeneration of the sample's model units with real model calls; it costs nothing either way.
  - (3) fold **R0-09** (deprecated aliases, role-era methods, dead scripts) into S2 (S1/S2).
  - (4) fold **R0-10** (a real engine version, F-11) into S6-10.
- **Recommendation:** yes to (2), (3) and (4), which are free whatever happens to the rewrite. Yes to (1) only if the owner is confident he will go through with the rewrite.
- **Owner answer (2026-12-14):** **all four moves approved**: (1) defer S0-08 (`worker_threads`) and S6-07 (check cache) into S7 (the owner is committed to the rewrite); (2) fold R0-07 (byte order) and R0-08 (`pack-tool`) into S5-08; (3) fold R0-09 (deprecated aliases, dead code) into the protocol 2.0 break; (4) fold R0-10 (real engine version) into S6-10. Apply the conditional "S7 note" lines in S0-08, S2-01, S5-08, S6-07, S6-08 and S6-10 as written.
- **As amended by OD-29 (same day):**
  - Move 1 applies as written: S0-08 is deferred into S7-R8 and written in Rust there; S6-07's cache is decided in Rust from S7-R2's measurement.
  - Move 2 is reshaped. **R0-07 (byte order) stays in R0, in TypeScript before `ts-oracle`**: the Rust port must match the oracle, and with no pack bump needed the lock simply reorders once. **R0-08 (`pack-tool`) moves to S5-08 and is written in Rust.**
  - Move 3 applies as written (removals in S2).
  - Move 4 applies; S6-10 is now written in Rust, so the engine version is a Rust feature.
- **Amended by OD-30:** move 3: aliases are simply deleted, none kept. Move 4: the version is a diagnostic string (the commit), with no release numbering.

### OD-26 Operation-log fallback epoch if YAML replay parity fails
- **Question:** `ir replay`, G2 `ir/hand-edited` and the CI replay re-execute operation logs through eemeli's Document round-trip. If the Rust Document port cannot reach 0 diffs at the R2 stop, what then?
- **Options:**
  - (a) **an epoch.** New lines carry `"engine": "rs-1"`. Older lines are verified by hash chain only (from/to linkage, `write` texts, final bytes) and not re-executed, and `ir replay` reports `legacy: n`. Consequences: the replay guarantee weakens only for drafts that exist at cutover, and the cutover note "freeze or close your drafts first" makes that set empty in practice. The sample has no operation logs, so CI's replay is unaffected.
  - (b) extend R2 until parity, with the effort open.
  - (c) stop the rewrite at R2. The TypeScript engine stays intact.
- **Recommendation:** decide at the R2 stop with the measured residue: (b) if the residue is a few known classes; otherwise (a). Never silently.
- **Owner answer (2026-12-14):** decide at the R2 stop from the measured leftovers: a few known classes → more time in R2; otherwise the versioned log epoch. Never silently.
- **Superseded by OD-30:** no epoch and no TypeScript-log replay parity. Old operation logs are dropped or regenerated; Rust's replay checks only the logs Rust wrote. The R2 stop no longer checks YAML.

### OD-27 Effort envelope
- **Question:** S7 is estimated at **~55–70 Opus session-days** on the subscription, including the harness and the test port. There is a contingency of +3–5 days (Document model) and +1–2 days (`cel-core` patches), and no model spend. Accept it?
- **Options:**
  - (a) **accept, with the stops at R2 (go/no-go), R5, R8 and R9, and a re-plan at R5 if R1–R5 exceed 40 days.**
  - (b) cap S7 at a fixed number of days and re-plan when it is reached.
  - (c) do not do the rewrite. Stream S then closes at S6, and Stream I aligns with the TypeScript engine as the plan said before this amendment.
- **Recommendation:** (a). The R2 stop is the cheap exit: the riskiest parts (YAML, CEL, JSON Schema, JS semantics) are proven or refuted before half the effort is spent.
- **Owner answer (2026-12-14):** (a): accepted, about 55–70 session-days on the subscription plus 4–7 days of contingency, with owner stops at R2, R5, R8 and R9 and a re-plan if R1–R5 exceed 40 days.
- **Amended by OD-30:** re-estimated at **≈ 47–60 session-days** (+1–2 contingency); the re-plan trigger is lowered to 32 session-days for R1–R5.

### OD-28 Byte order instead of ICU collation
- **Question:** 19 sites use `localeCompare` (ICU), including the lock file's key order.
- **Options:**
  - (a) **UTF-16 code-unit order everywhere, set in TypeScript before the tag.** Consequences: the sample's iOS lock reorders 7 of 48 keys once (hashes unchanged; folded into S5-08 under OD-25), and the Rust engine needs no ICU.
  - (b) keep ICU order and use ICU4X in Rust. Consequences: no sample byte moves, but ICU data versions in Node and ICU4X can drift (129/129 agreed on a small set), and the binary grows.
- **Recommendation:** (a).
- **Owner answer (2026-12-14):** (a): byte (UTF-16 code unit) order everywhere, done in S5-08 with the pack bump (OD-25 move 2); the sample's iOS lock reorders 7 of 48 keys once, hashes unchanged.
- **Amended by OD-29 (same day):** done in **R0-07, in TypeScript before `ts-oracle`**, not in S5-08. The Rust port must match the oracle, and no pack bump is needed: the sample's two lock files are rewritten once with the new key order, their hashes and the unit keys are unchanged, and no unit is regenerated.
- **Amended by OD-30:** reduced to "deterministic code-point order". The aim is that ordered lists compare equal as data in the differential; no file has to stay byte-identical, and the Rust engine rewrites the sample's files at R9.

### OD-29 The order of the waves
- **Question:** the plan put the rewrite after S6, so S3–S6 would be written in TypeScript and then ported. Should the order change?
- **Owner answer (2026-12-14):** **yes. New order: S0 → S1 → S2 → S7 (R0 … R9) → S3 → S4 → S5 → S6 → Stream I.**
  1. In TypeScript: S0 (hygiene and measurement), S1 (correctness), S2 (single green light), then S7's pre-wave R0, then the tag `ts-oracle`.
  2. S7, the Rust rewrite (R1–R9), proven against that oracle.
  3. In Rust, directly on the new engine: S3, S4, S5, S6. These are never written in TypeScript.
  4. Stream I, unchanged in position: it starts after Stream S closes, which is after S6.
- **Reasons:**
  - **The oracle is free of the audit bugs:** S1 makes the 11 audit tests green, so the port does not reproduce them bug for bug.
  - **The flow redesign is stable before porting:** S2's single green light is the shape that is ported, so R5/R7 port it once.
  - **S3–S6 are written once, in Rust:** no TypeScript version of the experiments' engine changes, the new judges, the evaluator, tiers, measurement validity or scale work.
- **Costs, accepted:**
  - the judge experiments (E1–E10) and the real-sample freeze wait for the rewrite;
  - `pack-tool` waits for S5-08 and is written in Rust there;
  - Node stays a runtime need for the packs' `.mjs` scripts on real tools until S5-08, so the Node removal is split into **(a)** S7-R9, the Node engine, and **(b)** S5-08, the pack scripts.
- **Plan effect:** §0 (order, branches, tags, stops), §1, §2.1-9/12/16, §2.2, §3, §5.0 (order table), §5.4 moved after S2 (sections renumbered in execution order: S7 is §5.4; S3 §5.5, S4 §5.6, S5 §5.7, S6 §5.8), the R0 items (R0-07 stays; R0-08 to S5-08; R0-09 in S2; R0-10 in S6-10), S7-R7 ports the harness tooling S3–S5 need (`cargo xtask judges`, `clarify-copy`, `prepare-copy`, `synth`), the S3–S6 items restated for Rust, the go/no-go list and cleanup inventory split into steps (a) and (b), §7, §8.5, §11, §12 producing waves, Appendix A, the top table.

### OD-30 No versioning, no backward compatibility; the IDE last
- **Owner directive (2026-12-14):** "Don't think about versioning. The app is being created and has no backward compatibility to keep. The only thing that matters is that the IDE is aligned as the LAST step, after the rewrite and after the gaps are closed."
- **What it removes:**
  - **Protocol:** the 2.0.0 major choreography, deprecated aliases, capability flags (§2.3, S0-01 dropped), version-skew handling, and the "1.x IDE refuses to connect" story. The protocol changes as items need (§2.1-15); `rpc.describe` and the generated docs stay.
  - **Data:** old `CH-n`/`D-nnn` IDs, legacy `{node}` pack handling, the operation-log epoch (OD-26), reading projects written by older engines, migration of open flows or records (S1-01, S1-17, S2-01), and compatibility-only version numbers. Version numbers stay only where engine logic uses them, such as the pack version in unit keys.
  - **S7:** byte identity across engines. The proof compares behaviour (YAML/JSON as parsed data, prompts as content: N9, N13; canonical hashes compared by value, as amended by OD-31); the eemeli emitter port, the Document-model port, JS formatting and ICU parity, mixed chains and the IDE gate are all gone. Byte identity remains only where one engine compares its own bytes. The sample and fixtures are regenerated by the Rust engine at R9.
- **What it keeps:** the order of OD-29; the IDE-last rule (Stream I after S6, one pass, to the engine at S6 exit); the shared `sherpa-protocol` crate for Stream I (OD-21).
- **Proposed default (owner may change):** if the rewrite stops at R2, S3–S6 resume in TypeScript from `ts-oracle`.
- **Effect on effort:** S7 is ≈ 47–60 session-days (was 54–69 under OD-29).
- **Plan effect:** header, top table, §0.4, §1.3, §2.1-15, §2.2, §2.3, S0-01, S1-01, S1-17, S2-01, the whole of §5.4 (goal, architecture, R0-07, R0-12, harness and N1–N13, slices, go/no-go, effort, risks, decisions), S5-08, S6-08, S6-10, §6, §8.5, §11, §12 (RQ-01, RQ-24, RQ-42, RQ-47), Appendix A; the IDE plan's §0.4 points 7–8 (patched copy `ide-plan.md`).
- **Amended by OD-31 (same day):** canonical hashes stay identical across the cutover (determinism, not compatibility), and no IDE is built during Stream S. Everything else in OD-30 holds.

### OD-31 Identical canonical hashes; no IDE builds in Stream S
- **Owner answers (2026-12-14):**
  1. **Canonical hashes stay identical across the TypeScript→Rust cutover.** This is determinism, not compatibility. Rust computes exactly the oracle's canonical-JSON hashes: JS key order, ECMAScript number formatting and UTF-16 sorting where they feed a hash (spike A: 137/137). That covers unit keys, the lock body and input hashes, approvals and packet hashes.
  2. **No IDE builds during Stream S.** The IDE-impact rule stays: after every engine change, its impact is recorded in the §12 queue (what, why, which IDE crate or screen, acceptance), taken from the protocol and doc diffs. Stream I does all IDE building and validation.
- **Plan effect:**
  - `sherpa-js` is limited to what hashes and fixed engine texts need, with oracle-identical `hashOf`.
  - N11: hashes are compared by value again.
  - R1 acceptance gains hash identity on 10⁶ values; R4 checks the lock with its hashes and has the sample pass with no re-lock; R5 requires identical packet hashes.
  - R9's `cargo xtask regen` only rewrites formatting: no unit regenerated, no model call. Go/no-go item 7 becomes "Sample and hashes".
  - SR-19 and the re-lock fallback are removed; SR-8 is raised to M/H.
  - §2.2 loses questions 7–9 (scratch-merge IDE build, tests and replay). §0.2-5 no longer builds the IDE; §6.1 has no scratch merges. C8 reads the IDE's recorded session files as data.
- **Unchanged:** YAML and other file formatting stays free (compared after parsing); OD-30 holds for everything else.

## 10. Done

The follow-up is done when: every Stream S item is done or waived by the owner in writing (deferred items of §5.9 excepted); the 11 audit tests (two rewritten for P-C) are `it` and green; every long step has a passing kill-mid-step test; every flow entry reaches `done` with exactly one recorded human approval; **the engine is the Rust binary of Wave S7**, its go/no-go list (§5.4) was accepted by the owner (items (a) at R9, items (b) at S5-08), the parity ledger is complete, both steps of the cleanup inventory are executed and no Node remains in the repository, its CI or its living docs; S3–S6 exist only in Rust; `cargo xtask ci` and the CI jobs are green on macOS (and the Ubuntu job); `docs/protocol.md`, `docs/ir-reference.md`, `docs/ide-guide.md` and `docs/sherpa.md` match the code; every IDE-visible engine change has a queue entry and every entry is drained or waived; the IDE's I-3 checklist and self-audit are complete on macOS, and the packaged IDE runs with its bundled engine on a Node-free account; each experiment that ran has its pre-registration and report; nothing was pushed or merged by the session.

---

## 11. Order and model use at a glance

**Order (OD-29, amended by OD-33): S0 → S1 → S2 → S7 (R0 … R9) → S3–S6 build → Stream I → S3–S6 measure.** Then CR-1 and Stream I-2 (owner, 2026-12-16; §6.3).

| Step | Language | Waits for | Model use (subscription, notional $) |
|---|---|---|---|
| §0 reply | — | — | none |
| S0 (S0-15 first; S0-08 deferred to S7-R8) | TypeScript | §0 reply | none |
| S1 | TypeScript | S0 | none; **stop** |
| S2 (with OD-25 move 3's removals) | TypeScript | S1 report + owner go-ahead | none; **stop** (go-ahead for S7) |
| S7-R0 (pre-wave; tag `ts-oracle`) | TypeScript | S2 report + owner go-ahead | none |
| S7-H, S7-R1, S7-R2 | Rust | R0 | none; **stop** after R2 (go/no-go) |
| S7-R3…S7-R5 | Rust | R2 go | none; **stop** after R5 |
| S7-R6…S7-R8 | Rust | R5 go | none; **stop** after R8 (go/no-go to delete the Node engine) |
| S7-R9 (cutover, step (a) of the Node removal, S7 report) | Rust | R8 go | none; **stop** (go-ahead for S3) |
| S3–S6 build (§5.4a, OD-33; with S6-10's engine version) | Rust | S7 report + owner go-ahead | none; **stop** (build report) |
| Owner merges `sherpa/followup` | — | build report | — |
| Stream I | Rust (IDE) | the merge + owner go-ahead | none |
| S3–S6 measure (§5.4a; S5-08: `pack-tool`, step (b) of the Node removal) | Rust | Stream I report + owner go-ahead; suite access (OD-2) | the batched set: ≈ $26 (E1 + G0) + $80–170 (E3–E8, E10, G0 accepts) + $20–30 writing + E9 $35–130 + S5-07 cost runs + the packs' G0 re-accept ≈ $2.4–3.1; **stop** (Stream S final report) |

If the subscription limit is reached at any point: stop, report, wait (OD-1). S7's cost is session time, not model spend: ≈ 47–60 Opus session-days (§8.5, OD-27, OD-30). A session-day is a unit of agent work, not a calendar day. The model spend of S3–S5 is unchanged in amount and comes after S7.

---

## 12. IDE re-alignment queue

Append entries here (format in §2.2) at the end of each Stream S work item whose IDE impact check says "yes". Stream I drains them in order and marks each `done in <commit>` or `waived by owner (<date>)`. The rows below are **pre-registered by this plan**; confirm or edit each when you implement its item, and add any you find. The protocol changes freely during Stream S (OD-30); the IDE is re-aligned once, last, to the protocol at S6 exit. RQ-39…RQ-48 are pre-registered by the S7 amendment (§5.4). The slice or item named in each confirms or edits it when its IDE impact check runs, and they are drained first in Stream I (I-2 order). **Producing waves after OD-29:** RQ-01…RQ-27 come from S0–S2 (TypeScript; S7 proves the Rust engine keeps them). RQ-25 and RQ-26 are completed by S4 items (S4-07, S4-11). RQ-28…RQ-38, and the S5-08/S6-10 parts of RQ-42 and RQ-47, are produced by the Rust engine after S7, when their items run. The queue's order of drainage in Stream I is unchanged.

| RQ | Engine item | IDE change (crate / screen) | Capability | Acceptance (IDE test) |
|---|---|---|---|---|
| RQ-01 | §2.1-15, OD-30 | regenerate the bindings for the protocol as it is at S6 exit (`sherpa-client`, `sherpa-protocol`; superseded by RQ-45's shared crate); no capability flags, no protocol-version refusal | — | binding test |
| RQ-02 | S0-04 | show `advisoryWhy`/`merged` on questions from judges | — | view-model test per reason |
| RQ-03 | S0-07 (TypeScript), S0-08 (at S7-R8, Rust) | relax refresh debounce and busy heuristics | `reads-linear`, `reads-off-loop` | live test: read answered during a long write |
| RQ-04 | S0-09 | show `recorded` vs counting approvals | — | tree view-model test |
| RQ-05 | S0-14, OD-13 | IDE CI and docs macOS-only; three-platform requirements deferred | — | IDE CI on macOS |
| RQ-06 | S0-15 | harness passes `--now`; copies prepared with `Q-1` handled | — | live suite with clock after 2026-12-24 |
| RQ-07 | S0-16 | refresh snapshot (`policy.show` is a read) | — | binding test |
| RQ-08 | S1-00 | Resume after engine crash/restart in every phase | `resumable` | kill-the-engine live test |
| RQ-09 | S1-01 | remove roles everywhere (`waiting.who`, approvers view, pre-check) | `no-roles` | call-log and view tests |
| RQ-10 | S1-02, S2-05 | no "partially applied"; failures after the green light as questions. Confirmed in S2-05 (0187): a question `by: "failure"`, `F-n`, at phase `green-light`, answered with `flow.answer`; options `spec`/`hand`/`pack`, or `keep`/`accept`/`adapt` with `hand: {target, path}` on code people own (no `hand.decide` in a flow); after `hand`/`pack`/`accept`/`adapt` the flow waits `unblock` on `flow.next`; after `spec`/`keep` it goes to `revise`; the IDE shows the question and its proposed default, never a G3 approval act | `transactional-apply` | FakeEngine failure test |
| RQ-11 | S1-03 | no post-write status discipline needed; handle `behind` before record status | `status-pure` | call-log test |
| RQ-12 | S1-04 | "another process is writing" (exit 4 with holder) | `process-lock` | live test with a concurrent CLI |
| RQ-13 | S1-05 | show the new `unblock` reason; snapshot only for the diff base | `flowb-hold` | live test: edit after start → unblock |
| RQ-14 | S1-06 | per-file fates in packets | `truthful-fates` | packet view test |
| RQ-15 | S1-07 | restage through the facade only | `stale-packet-restage` | call-log test: no advanced methods |
| RQ-16 | S1-08 | show dangling-approval problems | `rebase-after-result` | live rebase-to-done test |
| RQ-17 | S1-09, S1-13 | engine refusals for one-flow-per-IR and token merge | `ir-hold`, `token-merge` | negative tests show engine messages |
| RQ-18 | S1-10 | worktree stub; second server from it | — | worktree live test |
| RQ-19 | S1-11 | intent stall arrives as a question | — | live test of the stalled flow |
| RQ-20 | S1-12 | `flow.packetText` after restart | `packet-text` | restart test |
| RQ-21 | S1-14 | `parked` state, Resume, warning on shared IR | — | flow panel test |
| RQ-22 | S1-16 | running cost total on the flow panel | — | view test |
| RQ-23 | S1-17 | acts without keys; signing UI only for `signing: ssh`; drop approvers-file gate | `signing-optional` | live flow to `done` with no key |
| RQ-24 | S2-01 | flow driver for iteration + one green light; remove brief/Behavior/Result approve drawers | `green-light` | headless flow tests for every entry; call-log: one approval |
| RQ-25 | S2-02, S2-03 (TypeScript, ported in S7); S4-07 (Rust) | judge questions in the inbox, grouped by subject, with evidence and proposed answer | — | inbox grouping test |
| RQ-26 | S2-04, S2-06, S4-11 | green-light drawer (clarified items with provenance, evaluator verdict, "why not yet"). S2-06 (0188): before the packet, `waiting.why` says why the green light is not proposed yet, and `waiting.questions` are `by: "evaluator"` (`E-n`, answered `yes`/`no` with `flow.answer`, default `yes`); no packet waits until they are answered | — | drawer view-model test |
| RQ-27 | S2-07 | cross-platform proposal card. S2-07 (0189): a neutral code flow's step `cross-platform` (phase `backport`); its question is `by: "crossplatform"`, `XP-n`, answered with `flow.answer`: `accept`/`refuse` on a proposal (the question carries the behaviour, the words and the per-platform mapping), `keep`/`set aside` on a vocabulary gap, whose extension is in `.sherpa/followups/<CH>.yaml` | — | question card test |
| RQ-28 | S3-05, S4-08 (Rust) | verdict provenance (replayed / sampled k/n / flaky) | — | gate popover test |
| RQ-29 | S4-01…S4-05 (Rust) | new question/diagnostic kinds (blind-scenario step diff; brief ⇄ behaviour card) | — | findings view tests |
| RQ-30 | S4-09, S5-08 (Rust) | refresh Markdown and sample fixtures | — | fixture replay |
| RQ-31 | S4-12 (Rust) | provenance shows the model and tier each gate used | — | provenance view test |
| RQ-32 | S5-04, S5-05 (Rust) | bind `trace.matrix`; drop "from this machine's logs" label | — | binding test |
| RQ-33 | S6-02 (Rust) | cost preview from `flow.plan`/`gate.plan` | — | confirm-threshold test |
| RQ-34 | S6-04 (Rust) | suggest `gc` over a threshold (`gc.plan`) | — | settings view test |
| RQ-35 | S6-05 (Rust) | `flow` event; `seq` + `rpc.since`; drop own `generated/` watcher where capable | `flow-event`, `events-seq`, `watch-generated` | reconnect test; call-log: no post-event status reads |
| RQ-36 | S6-07 (Rust) | per-file `ir.check` | — | IR edit test |
| RQ-37 | S6-08 (Rust) | non-numeric IDs; titles beside IDs | — | tree and parser tests |
| RQ-38 | S6-09, S6-10 (Rust) | `leaks` locations; each drained `F-nn` | — | per entry |
| RQ-39 | S7-R8, S7-R9 (Rust engine, no Node) | discovery without Node: delete `check_node`, `NoNode`/`OldNode`, `file_url`, the `dist/` and `tsx` rules and `stale`/`newest`; new order setting → bundled `Contents/MacOS/sherpa` → `<repo>/target/release/sherpa` → `sherpa` on the login-shell `PATH`; status bar names the rule (`sherpa-client::discover`, settings view) | — | discovery unit tests per rule; first run on an account with no Node; `NotFound` message names the three places |
| RQ-40 | S7-R9; IDE follow-up **F-26** | `cargo xtask package` builds the engine (`cargo build --release -p sherpa-cli` at the root), copies it into `sherpa IDE.app/Contents/MacOS/`, signs it inside the app (hardened runtime; notarization covers nested code when Q-10 gives an identity); `ide/README.md` install shrinks (`xtask/src/package.rs`) | — | `codesign --verify --strict --deep` on the package; the packaged app finds and runs its own engine with no `sherpa` on `PATH` |
| RQ-41 | S7-R8; IDE follow-up **F-25**, refinement **Q-9** | re-baseline the start-up budget against the native engine (expected well under 3 s: hello in ms instead of 0.8–1.2 s); keep or drop I9's start-up ordering by measurement; plan §8.1 updated | — | `cargo xtask budget 3` on the packaged app: first open ≤ 3 s with the margin recorded; Q-9 closed |
| RQ-42 | S6-10 (Rust; R0-10 moved there by OD-25 move 4); IDE follow-up **F-11** | show and log the real `engine.version` (`<semver> (<commit>)`) for diagnostics (`sherpa-client` hello, status bar, About); no skew warning (OD-30) | — | hello test with a FakeEngine version string |
| RQ-43 | S7-R0-02; IDE follow-up **F-10**; IDE decision 0004 | testkit: `SHERPA_ENGINE=<path>` override, `Sample::engine()` without `node` on `PATH`; `Sample::env()` adds `SHERPA_TOOLS=<tools recording>` so flows A and B reach `done` live; optionally an in-process engine over a duplex pipe for fast tests; `FakeEngine` kept for protocol and failure tests (`sherpa-testkit`) | — | `flows_live.rs`, `code_live.rs` reach `done` against the Rust engine; IDE decision recording that 0004's FakeEngine-only proofs are superseded |
| RQ-44 | S7-R9 | IDE CI builds the engine with cargo (same workspace or path), runs the live suites against it; no Node in any IDE job (IDE workflow) | — | IDE CI green on macOS with no Node installed |
| RQ-45 | S7-R8 (OD-21 = shared crate, answered yes) | depend on the engine's `sherpa-protocol` (typed params/results) instead of `xtask generate` + `fixtures/rpc-describe.json` → `methods.rs`; keep the snapshot test as a binding check; delete the generator (`sherpa-protocol`, `xtask/src/generate.rs`, `ide-core` call sites) | — | the IDE builds against the engine crate; snapshot test equals the Rust engine's `rpc.describe`; a deliberate wire change in a scratch branch breaks the IDE build |
| RQ-46 | S7-R9 | docs: `ide/README.md` (install = the app, or `cargo xtask package`), `docs/ide/plan.md` §7.1 D6 and §8.1, `docs/ide-guide.md` §3 (how a client starts the engine: `sherpa serve`, no `npx tsx`); F-12 marked obsolete | — | docs review in I-1; `git grep` for `npm`/`npx`/`tsx` under `ide/` and `docs/ide/` (living docs) empty |
| RQ-47 | S7-R0-05, S7-R0-07, S7-R8; refinement **Q-11**, IDE follow-up F-05 | update any IDE test that matched a library error text or a list order changed by the code-point ordering; re-measure the engine's idle CPU with `--watch 2` against the Rust watcher and answer Q-11. (The legacy-pack and hook-advice parts were dropped by OD-30.) | — | idle CPU recorded in the I-5 report |
| RQ-48 | S7-R9 (OD-20 answered: the IDE depends one-way on the engine crates) | make `ide/crates/*` and `ide/xtask` members of the root workspace (one `Cargo.lock`, one `rust-toolchain.toml`, one `deny.toml`, `default-members` = engine crates so engine CI stays light); move `xtask` subcommands under one `xtask` or keep two named ones | — | `cargo build --workspace` and both CIs green; `cargo deny check` once |
| RQ-49 | S0-12 | self-check: the IDE's own diff writer near the end of a file | — | `git apply --check` test of an edit within three lines of the end |
| RQ-50 | S0-10 | none in v1 (the IDE starts `serve` without `--allow-env`); show `override` if a screen ever shows `target.show` | — | none |
| RQ-51 | S1-18 (T9, 0181) | delete the edit and direct-rename client code; rename dialog from `flow.preview`, then `flow.start {refactor}` | — | rename dialog view test |

### Queue entries confirmed or added as items land (§2.2 format)

### RQ-06: the harness answers Q-1 and may shift the clock
- Engine change: S0-15 (0174), commit noted in the S0 report.
- What changed: `sherpa serve` and every CLI command take `--now <ISO>` / `SHERPA_NOW` (the clock starts at that instant and runs); refused with exit 5 without `SHERPA_RECORDING` or on the engine's own `examples/notes`. `scripts/prepare-copy.ts` prepares a sample copy with `Q-1` answered. No wire change.
- Why the IDE must follow: the IDE's live suite runs a real-clock `sherpa serve` on sample copies; its harness already answers `Q-1` (`sherpa-testkit` `Sample::prepare`), but a test that needs a date (parking, due dates) has no way to set one.
- IDE crate / screen: `sherpa-testkit` (spawn arguments, copy preparation); no screen.
- IDE follow-up it closes or touches: none (the IDE plan's 0.5 N-1 note becomes history).
- Acceptance: the IDE's live suite green with the system clock after 2026-12-24; one live test that passes `--now` and sees a parked brief.
- Behaviour name: `"clock-override"`.

### RQ-07: `policy.show` is a read
- Engine change: S0-16 (0176).
- What changed: `policy.show` flag `reads: false` → `reads: true` ("reads, answered at once" in `docs/protocol.md`); same parameters and result.
- Why the IDE must follow: its generated bindings (`ide/fixtures/rpc-describe.json`, `methods.rs`) still say the method writes; the snapshot test fails until regenerated.
- IDE crate / screen: `sherpa-protocol` bindings (superseded by the shared crate, RQ-45); no screen shows the policy in v1.
- IDE follow-up it closes or touches: the IDE plan's §11 candidate 11.
- Acceptance: the binding test against the engine at S6 exit.
- Behaviour name: none.

### RQ-49: the IDE's own diff writer at the end of a file (self-check)
- Engine change: S0-12 (C-16): `unifiedDiff` no longer writes a phantom empty context line after a final newline, and marks a missing final newline as git does.
- What changed: engine-internal (the G0 change case and tests); no wire change.
- Why the IDE must follow: the IDE writes its own diffs for flow B (`ide-editor/src/diff.rs` `unified`, on the `similar` crate). Read on 2026-12-14: it already writes "\ No newline at end of file" and has `git apply` tests (`a_missing_final_newline_is_said_as_git_says_it`, `git_applies_the_diff_under_the_target_root`), but no test of an edit within three lines of the end of a file.
- IDE crate / screen: `ide-editor` diff writer; no screen.
- IDE follow-up it closes or touches: none (I-3 item 15).
- Acceptance: an IDE test that applies, with `git apply --check`, a diff of an edit within three lines of the end of a file ending in a newline.
- Behaviour name: none.

### RQ-04: status and workspace.state name only approvals the gates count
- Engine change: S0-09 (S-12).
- What changed: `status` `briefs[].g1`, `irs[].g2` and `targets.<t>.g3` name only records that hold (the predicate of `findApproval`); a record of the same content that does not hold is named in the new `recorded` (briefs, IRs) or `g3Recorded` (by IR). `workspace.state` `approvals[]` gains `counts: boolean`. G4's layer 4 now counts only G3 approvals that hold. On the committed sample (unsigned, unratified) every `g2` becomes `null` with `recorded` set.
- Why the IDE must follow: the activity bar treats any `g2` as passed (`ide-core/src/activity.rs:107`, read on ide/main 2026-12-14): it still works, but a frozen IR whose record does not count now shows its last G2 run instead, and the IDE says nothing of the record. The IDE has no "recorded (unverified)" guard to remove.
- IDE crate / screen: `ide-core` model (`model.rs` `Ir`, the approvals list) and activity bar; the tree's IR row.
- IDE follow-up it closes or touches: none.
- Acceptance: a tree view-model test: an IR with `g2: null, recorded: "G2-…"` shows "recorded, not counted" with the record's ID; one with `g2` set shows approved; an approval with `counts: false` is not shown as approved.
- Behaviour name: `"status-verified-approvals"`.

### RQ-50: project settings from the environment need `--allow-env` (numbered RQ-08 in the S0-10 commit by mistake)
- Engine change: S0-10 (S-9, OD-19).
- What changed: a `SHERPA_<TARGET>_<FIELD>` variable sets a project-scope field only when the engine runs with `--allow-env` (CLI and `sherpa serve`); `target.show` then reports it with `override: true`. Plan ordering compares IDs by code unit, not `localeCompare`.
- Why the IDE must follow: only if it renders a setting's source. The IDE starts `sherpa serve` without `--allow-env` (read on ide/main 2026-12-14: `sherpa-client/src/spawn.rs` starts `serve` with no `--allow-env`), which is the right default; no change is needed unless a later screen shows `target.show`.
- IDE crate / screen: none in v1 (no screen shows `target.show`).
- IDE follow-up it closes or touches: none.
- Acceptance: none beyond the engine's test; noted for the IDE audit (I-5).
- Behaviour name: none.

### RQ-03: reads load the project once (TypeScript part)
- Engine change: S0-07 (S-1); S0-08 (reads off the event loop) follows at S7-R8.
- What changed: `status`, `workspace.state`, `flow.status` (spec branch) and `checkWaiting` load the project once per call; a change's caps read its own run log, not the project's metrics. Results are identical (the sample's `status` is a snapshot in `test/scale.test.ts`). Measured: +10 features, `status` 16 loads and 2.8 s → 1 load and 0.6 s; `workspace.state` 18 loads → 1.
- Why the IDE must follow: the IDE reads `workspace.state` after a 150 ms settle on every `workspace` event (`ide-core/src/session.rs:22`, read on ide/main 2026-12-14), and follows plan §0.5's "no `flow.status` or `workspace.state` during a long write". The first still holds; the second can relax only once S0-08 keeps reads off the event loop.
- IDE crate / screen: `ide-core` session (refresh), the busy indicator.
- IDE follow-up it closes or touches: the IDE plan's §0.5 rule on reads during writes (with RQ-36 at S7-R8).
- Acceptance: a live test: a `workspace.state` sent during a long write is answered before the write ends (after S7-R8).
- Behaviour name: `"reads-linear"` (here), `"reads-off-loop"` (S7-R8).

### RQ-02: why a judge's finding did not block
- Engine change: S0-04 (J-1, J-15), 0177.
- What changed: stored findings, `finding.list` results and `workspace.state`'s findings gain `advisoryWhy` (`by-design`, `evidence-not-found`, `element-not-own`, `author-flag`, `merged`, `unmeasured`) on advisory findings and `merged` (a count) on any finding. Additive; nothing else changes.
- Why the IDE must follow: the IDE models findings with a `severity` string (`ide-core/src/model.rs:97`, `ir.rs:204,455`, read on ide/main 2026-12-14) and shows advice with no reason. A reviewer of a packet needs to know whether advice could never block or failed a check.
- IDE crate / screen: `ide-core` model (finding), the IR view's margin and finding list, the review page (Stream I).
- IDE follow-up it closes or touches: none.
- Acceptance: a view-model test per reason: each `advisoryWhy` renders its sentence; `merged: n` shows "n more like it".
- Behaviour name: none.

### RQ-17: one flow per IR until its Result is applied (S1-09 part)
- Engine change: S1-09.
- What changed: a flow holds its IR from its start until its Result is applied or it closes (`RELEASES_IR`: `done`, `closed`), not only until `ready`. A second flow, a direct `ir.freeze` or a `flow.start` on a held IR is refused with "held by the change CH-n … frozen by that change's Result". The Result's own freezes pass.
- Why the IDE must follow: the IDE's guard "one flow per IR" (it checks open flows before offering Start) duplicates the engine and can disagree with it; it should show the engine's refusal instead.
- IDE crate / screen: `ide-core` flow driver (start), the flow launcher; the inbox's "start a flow here" action.
- IDE follow-up it closes or touches: none.
- Acceptance: a negative test on the IDE's launcher shows the engine's message; no IDE-side count of open flows remains.
- Behaviour name: `"ir-hold"`.
- S1-13 (token-merge): a token flow's Result applies the person's values (`token.edits`, each `before → after`) to the token file as it is then, so another token changed meanwhile stays; a value the flow changed that changed again is refused (exit 5, `data.rule: "token/changed"`, at the Result packet). Starting a token flow no longer writes the token file (the proof is made in a copy). The IDE's guard "no two token flows at once" is no longer needed; it shows the refusal. Behaviour name `"token-merge"`; acceptance: a live test with two token flows on different tokens, both applied.

### RQ-11: reads write nothing; `behind` before the record's status
- Engine change: S1-03.
- What changed: `flow.status`, `change.status` and every method marked `reads` write nothing. A flow whose base moved is reported `behind` by the read (`waiting` is the rebase) and recorded as behind only by the next write (`flow.next`, `change.rebase`). A finished flow (`done`, `closed`) is never made behind. A Result records what it froze as it goes (`result.frozen`, `made`).
- Why the IDE must follow: the IDE's rules "no `flow.status` or `workspace.state` while a long write runs" (IDE plan §0.5, C-4) and "read the record's status before `behind`" become wrong: a read may come at any time, and `behind` from a read is what the IDE shows.
- IDE crate / screen: `ide-core` flow driver (status polling), the flow panel.
- IDE follow-up it closes or touches: the IDE plan §0.5 C-4 note becomes history.
- Acceptance: a call-log test where the IDE reads `flow.status` during a long `flow.next` and the record on disk is unchanged by the read.
- Behaviour name: `"status-pure"`.

### RQ-15: a stale packet is staged again through `flow.next`
- Engine change: S1-07.
- What changed: approving a packet that is no longer what the engine would apply is refused with exit 5 and `data.rule: "packet/stale"` (was exit 1 with a message). The flow drops the stale packet; `flow.next` stages a new one. Asking for another fate after the Result packet was staged (`flow.next {fate}`) stages the packet again for that fate.
- Why the IDE must follow: the IDE recovers from a moved Result by calling advanced methods (C-5 workaround); with the rule it only calls `flow.next` and shows the new packet.
- IDE crate / screen: `ide-core` flow driver (approve), the Result drawer.
- IDE follow-up it closes or touches: the IDE plan §0.5 C-5 note becomes history.
- Acceptance: a call-log test: a stale approve is followed by `flow.next` and nothing else.
- Behaviour name: `"stale-packet-restage"`.

### RQ-19: a stalled intent comes back as a question
- Engine change: S1-11.
- What changed: a spec flow whose intent produced no new scenario while its IR is still frozen waits `{who: "person", what: "intent", act: "flow.intent", questions: [{id: "intent-again", by: "stall"}], why}` instead of stalling with no next step; `flow.intent` starts the next round.
- Why the IDE must follow: the IDE shows a stalled flow as "nothing to do"; it must show the question and the intent field.
- IDE crate / screen: `ide-core` flow driver (waiting kinds), the flow panel's intent field.
- IDE follow-up it closes or touches: none.
- Acceptance: a live test of the stalled flow: the IDE shows the question and a second intent starts round 2.
- Behaviour name: none.

### RQ-16: a flow can be rebased after its Result was applied
- Engine change: S1-08.
- What changed: a rebase keeps the G2 approvals of the versions the flow froze itself and, after an applied Result, goes to `ready` (not back to `scenarios`). `status` gains `unapproved: [{ir, version, approval}]`, the frozen versions whose approval record is missing.
- Why the IDE must follow: the IDE has no view of a frozen version without its approval record, and its rebase screen assumes the flow restarts.
- IDE crate / screen: `ide-core` workspace model (status), the IR tree's frozen versions, the flow panel after rebase.
- IDE follow-up it closes or touches: none.
- Acceptance: a live rebase-to-done test; a fixture with `unapproved` renders its warning.
- Behaviour name: `"rebase-after-result"`.

### RQ-12: another process is writing
- Engine change: S1-04 (0180).
- What changed: a command that writes, and each write of `sherpa serve`, holds `.sherpa/.lock`. A write while another process holds it stops with exit 4, `data: {exit: 4, paused: true, holder: {pid, host, startedAt, command}}`; reads are answered. Files are written whole (temporary file, then rename).
- Why the IDE must follow: the IDE detects a concurrent CLI by `by: "outside"` in `workspace` events during its own write; with the lock it gets an exit-4 refusal naming the holder, and can offer to retry.
- IDE crate / screen: `ide-core` call handling (exit 4 with `holder`), the status line's "another process is writing … retry".
- IDE follow-up it closes or touches: none.
- Acceptance: a live test with a concurrent CLI holding the lock: the IDE shows the holder and its retry succeeds once the CLI is done.
- Behaviour name: `"process-lock"`.

### RQ-09: no roles
- Engine change: S1-01 (0178).
- What changed: people have no roles. `waiting.who` is `"person"` or `"machine"` (`"owner"` is gone); `approvers.list` and `approvers.simulate` lose `roles`; a port's exception packet says `signer: "a person of the project"`; no act is refused for a role.
- Why the IDE must follow: the IDE pre-checks "whether the key's role suffices" and disables Sign (IDE plan §0.4 conflict noted in I4); that check and its UI disappear.
- IDE crate / screen: `ide-core` signing model, the signing drawer, the approvers view.
- IDE follow-up it closes or touches: the I4 note "Sign disabled when the role is insufficient".
- Acceptance: call-log and view tests: no role is read or shown; any person signs.
- Behaviour name: `"no-roles"`.

### RQ-23: acts need no key unless the project signs
- Engine change: S1-17 (0179).
- What changed: `signing: none | ssh` in `.sherpa/config.yaml`, `none` by default. With `none` an act records the git author (`by`, `author`) and needs no key and no approvers file; a `key` param is not used. With `ssh` an act with no key is refused, exit 5, `data.rule: "signing/no-key"`. `capabilities.signing` is now the project's mode (`none` | `ssh`); `capabilities.acts` (`local` | `none`) says whether the connection may act. Signed records carry `keySource`.
- Why the IDE must follow: the IDE disables every act when there is no approvers file and advises `approvers simulate`; it reads `capabilities.signing` as "this connection may sign".
- IDE crate / screen: `sherpa-client` handshake (capabilities), `ide-core` signing model, the signing drawer (key picker only for `ssh`), the welcome screen's approvers advice.
- IDE follow-up it closes or touches: the simulated-signer advice of I3–I6.
- Acceptance: a live flow to `done` on a sample copy with no key and no approvers file; with `signing: ssh` and no key the IDE shows the setting to fix.
- Behaviour name: `"signing-optional"`.

### RQ-10: a Result is applied whole or not at all
- Engine change: S1-02 (0180).
- What changed: a signed Result runs in a copy and comes into the project in one journaled swap; a failure leaves every project file as it was and the change's `outcome` says why (no `result.applied: false` with freezes left behind). The person's code of the flow is kept under `.sherpa/changes/<id>/before-apply/`.
- Why the IDE must follow: the IDE has a "partially applied" state and recovery for it; that state no longer exists.
- IDE crate / screen: `ide-core` flow model (Result states), the Result drawer.
- IDE follow-up it closes or touches: none.
- Acceptance: a FakeEngine failure test: a failed Result shows the reason and the flow can ask for the Result again; no "partially applied" view remains.
- Behaviour name: `"transactional-apply"`.

### RQ-13: an in-place code flow holds its files
- Engine change: S1-05.
- What changed: a code flow started in place declares its model files `in-change` (`hand.list` shows them, `note: "held by CH-n"`) until its Result or its close; `generate` and another flow's Result leave them alone, and a Result restores only its own files (others' work in progress is set aside in the Result's copy and put back). When a held file changed since the start, `flow.status` gives `step: "edit-changed"`, `waiting {who: "person", what: "unblock", act: "flow.next", why: "your edit changed since the flow started (…)"}`; `flow.next {confirm: true}` takes the files as they are and runs the step; `flow.check`, the Result packet and the Result refuse with exit 5, `data.rule: "edit/changed"`. The change record carries `held: {path: hash}`.
- Why the IDE must follow: the IDE's guards "block `generate` and other Results on a target with an open flow B" and "snapshot before any engine write" are now the engine's (keep the snapshot only as the diff base, IDE follow-up 5); the new wait must be shown with its two choices (start again, or confirm).
- IDE crate / screen: `ide-core` flow driver (waiting kinds, `confirm`), the code view's held-file marker, the hand-code table (`in-change` rows).
- IDE follow-up it closes or touches: IDE follow-up 5 (narrowed to the diff base).
- Acceptance: a live test: edit a held file after start, the IDE shows the reason, Confirm runs the step; no client-side block of `generate` remains.
- Behaviour name: `"flowb-hold"`.

### RQ-14: per-file fates in the Result packet; a truthful exception freeze
- Engine change: S1-06.
- What changed: the Result object gains `fates: [{path, fate: "kept" | "start" | "reverted"}]` (additive; `files` stays a list of paths): what becomes of each file of the person's edit. The packet's text says it in words (paths only in its References). An exception `freeze` with no draft makes the flow `neutral` (the Result then keeps the edit on the platform or sets it aside, as for any neutral flow); on a spec flow's draft it makes it `revised` and Verify runs again; `ready` only for a code flow's draft.
- Why the IDE must follow: the IDE warns "an exception freeze will revert the edit" by its own reasoning; it can show the packet's `fates` instead, per file.
- IDE crate / screen: `ide-core` Result model, the Result drawer (per-file fates), the exception drawer.
- IDE follow-up it closes or touches: none.
- Acceptance: a packet-view test renders each fate; the IDE's own revert warning is gone.
- Behaviour name: `"truthful-fates"`.

### RQ-18: a worktree flow's stub in the main tree
- Engine change: S1-10.
- What changed: `flow.start {worktree}` is refused (exit 5, `data.rule: "worktree/uncommitted"`) while `.sherpa/` or the target's folder has uncommitted files other than the edit's own, naming them; the flow's base is computed in the worktree; the main tree keeps a stub record (`status: "elsewhere"`, `worktree: <path>`), listed in `workspace.state.changes`, that holds the flow's IR and its ID. `flow.status` on the stub gives `step: "elsewhere"`, `waiting {what: "unblock", why: "this flow lives in <path>; open a server there …"}`; a stub is never behind.
- Why the IDE must follow: the IDE tracks worktree flows itself and opens their window; it should read the stub (status `elsewhere`, `worktree`) and show the refusal's reason when it offers the worktree mode (decision 0008 of the IDE offered it with uncommitted work elsewhere in the target).
- IDE crate / screen: `ide-core` workspace model (the `elsewhere` status), the flow launcher (worktree mode), the window per worktree flow.
- IDE follow-up it closes or touches: IDE decision 0008 (its offer condition becomes the engine's).
- Acceptance: a live worktree test: the main window shows the stub and opens the worktree's window from it; a start with uncommitted frozen work shows the engine's reason.
- Behaviour name: none.

### RQ-20: the packets a person was shown, read back by hash
- Engine change: S1-12 (OD-8).
- What changed: every packet a flow stages (G1's, Behavior, the Result) is kept with the flow, `.sherpa/changes/<id>/packets/<hash>.md` (the exact text) and `.json` (the object), committed. New read `flow.packetText {id, hash}` → `{id, hash, text, object}` (CLI `flow packet-text <CH-n> <hash>`); `-32602`-free refusal `packet/unknown` (exit 5) for a hash it never staged. An act on a hash the flow never staged is refused, exit 5, `data.rule: "packet/unseen"`.
- Why the IDE must follow: after a restart the IDE stages the packet again to show it (IDE plan rule 3.7 fallback), which costs a staging and may show a newer packet than the one waiting; it reads the kept one instead.
- IDE crate / screen: `sherpa-client` method binding, `ide-core` packet cache, the approval drawers (G1, Behavior, Result), the flow history.
- IDE follow-up it closes or touches: IDE plan follow-up 1b.
- Acceptance: a restart test: the drawer shows the packet from `flow.packetText` and no staging call is made.
- Behaviour name: `"packet-text"`.

### RQ-21: close takes the drafts back; park is a state a person resumes
- Engine change: S1-14 (OD-15).
- What changed: `flow.decide {choice: "close"}` takes the flow's drafts back to their last frozen version (a recorded operation, the chain stays whole) and lets go of the IR and files; the outcome names each IR taken back. `park` gives a new status `parked` (with `before: "exception"`): the flow keeps holding its drafts and files, another flow on the IR is refused naming it (`… (CH-n, parked)`), and `flow.status` gives `step: "parked"`, `waiting {what: "resume", act: "flow.resume"}`. New write `flow.resume {id}` (CLI `flow resume <CH-n>`), or `flow.next`, takes it back to the decision it parked at.
- Why the IDE must follow: the IDE shows a parked flow as closed and cannot resume it; it must show the parked state, a Resume action, and the refusal on the held IR.
- IDE crate / screen: `ide-core` flow model (`parked`), the flow panel (Resume), the exception drawer (what close and park do), the IR view's held marker.
- IDE follow-up it closes or touches: none.
- Acceptance: a flow-panel test: park, Resume, the decision again; close shows the IRs taken back.
- Behaviour name: none.

### RQ-22: the running total of a flow
- Engine change: S1-16 (OD-11).
- What changed: `flow.status` and every `progress` event carry `spentUsd`, the flow's running total at the config's prices, staged runs included (a step working in a copy counts the copy's spending as it goes). No cap applies unless the project sets `budgets.change`; when it does, one check runs before every step of `flow.next`, with the high-risk pair for a high-risk IR, and stops with exit 3 as before.
- Why the IDE must follow: the IDE shows cost only from `flow.cost` on demand; the total belongs on the flow panel, live during long steps.
- IDE crate / screen: `ide-core` flow model and progress handling, the flow panel (running total), the status line during a long step.
- IDE follow-up it closes or touches: none.
- Acceptance: a view test: the panel shows `spentUsd` from status and updates it from progress events.
- Behaviour name: none.

### RQ-08: a stopped step resumes
- Engine change: S1-00 (P-B).
- What changed: every long step of a flow, stopped at a model call or at a write (a crash, a kill, a cancel), goes on with `flow.next` (or the person's act again) to the end a run nobody stopped would reach: the same files, no model call paid twice (answered calls come from the cache), no temporary file left. Logs are appended in whole lines: a torn last line left by a crash is not a record, is ignored by readers and cut by the next append. The harness `test/resume.test.ts` proves it per step (decision 0182); capability `"resumable"`.
- Why the IDE must follow: after an engine crash or restart the IDE treats the interrupted step as failed and offers nothing; it should offer Resume on the flow (one `flow.next`) and never assume a step failed for good.
- IDE crate / screen: `ide-core` engine supervision (restart), the flow panel (Resume after a crash), the status line.
- IDE follow-up it closes or touches: none.
- Acceptance: a kill-the-engine live test: the engine is killed in a long step, restarted, and Resume reaches the same end.
- Behaviour name: `"resumable"`.

### RQ-51: no direct IR edit; a rename is a spec flow
- Engine change: S1-18 (T9, decision 0181).
- What changed: `ir.edit` and `ir.rename` are gone from the protocol and the CLI (-32601 now). A rename is `flow.preview {ir, refactor}` (a read: versions it opens, values it changes, prose, derived names to tick), then `flow.start {mode: spec, ir, refactor: {kind: rename, element, to, derived?}}`; the flow's first step is `refactor` (phase `ir`, the engine's, no model call), then G2 and the one green light. Flow A's entry `ir-edit` is now `drafts` (drafts the engine wrote). New refusals `rename/not-derived`, `rename/draft`; `rename/frozen` and `rename/frozen-dependent` no longer reach a client.
- Why the IDE must follow: the IDE keeps unused view-model and client code for the element edit and the direct rename (hidden since §0.4 point 9); its rename preview is built from `ir.refs`, and "Propose this rename…" opens a spec flow from a typed intent instead of the refactor.
- IDE crate / screen: `sherpa-client` bindings (regenerate), `ide-core` IR edit and rename models (delete), the rename dialog (preview from `flow.preview`, derived names to tick, then `flow.start {refactor}`), the flow panel (step `refactor`).
- IDE follow-up it closes or touches: IDE plan §11 candidate 2 (no dry run, no derived names) is closed.
- Acceptance: a view test: the rename dialog shows the preview's values and derived names, starts the flow with the ticked ones, and the flow panel shows the `refactor` step.
- Behaviour name: none.

### RQ-24: one green light per flow
- Engine change: S2-01 (P-A, decision 0183).
- What changed: a flow has one approval, the green light. `flow.approve` is gone (-32601), with no alias. During iteration the person confirms the brief at G1 and each round's scenarios with `flow.confirm {id, packet}`: a recorded answer bound to the packet hash, kept in the flow record (`confirmed.brief`, the round's `behavior`), not an approval. The new phase `green-light` comes after `g2`: `flow.next` runs the step `green-light-packet` (`flow.greenLightPacket {id, fate?, reason?}` replaces `flow.resultPacket`), then `waiting {what: "green-light", act: "flow.greenLight", packet}`. `flow.greenLight {id, packet, fate?, reason?}` writes one record `GL-<CH-n>-<n>` in `.sherpa/approvals/` (the IRs with version and hash, the targets, the confirmed brief, the decisions) and applies everything whole (S1-02): freezes, code of both targets, G3. G3 has no person layer: when its programs pass after a green light, the engine records a verdict in `.sherpa/verdicts/G3-<IR>@<target>-<code12>.yaml`. G1's last layer is `confirmation`, G2's is `green light`. `gate.approve` takes G5 only (`gate/flow-only`, exit 5, for G1–G3); `ir.freeze` is gone. `waiting.approve` is replaced by `waiting.confirm` (`"brief"|"scenarios"`); `flow.status`/`status` give each brief's `confirmed` and each IR's `greenLight`. A flow counts one decision (the green light); confirmations and intents are interactions. Removed with it (S7-R0-09): the `change.*` aliases, `sherpa change …`, `tools.gradle`, `approvals.ratify`, `e1.table`, `lock.migrate`.
- Why the IDE must follow: the IDE's flow driver and packet drawers bind `flow.approve` with `approve: brief|behavior|result`, its tree shows G1/G2/G3 approvals and its gate panel offers `gate.approve` on G1–G3; all of it is refused now.
- IDE crate / screen: `sherpa-client` bindings (regenerate), `ide-core` flow driver (confirm and green-light waits), the inbox and packet drawers (one green-light drawer; brief and scenarios as confirmations), the project tree (green light per flow and IR, G3 verdicts), the gate panel (approve on G5 only).
- IDE follow-up it closes or touches: RQ-26 builds the drawer's content on it.
- Acceptance: headless flow tests for every entry, each ending with one `flow.greenLight` call and no other approval in the call log.
- Behaviour name: `"green-light"`.

### RQ-25: judge questions in the inbox (S2-02, S2-03)
- Engine change: S2-02 (P-A, decision 0184) and S2-03 (decision 0185): coverage gaps are the same questions, `g2.uncovered:<R-n>:<element>`, anchored at the element where the requirement should live, on feature, domain and port files.
- What changed: what a judge of G2 finds and does not block is a question for a person before the green light. `flow.status` gives `waiting {what: "answer", act: "finding.decide", questions}`; each question has `gate`, `artifact` (where `finding.decide` finds it), `about: [file it names, element]`, `options` (keep / change), `default` (the engine's proposal) and `judged {judge, check, element, evidence, advisoryWhy?}`. Keep: `finding.decide {action: "dismiss", reason: "answered by …"}`; change: `finding.decide {action: "uphold", reason}`, after which the flow goes to the reviser and Verify. A G2 run with questions open shows no packet. Findings carry `ask {about, proposed}`.
- Why the IDE must follow: the IDE shows G2's advice in the behavior packet and never offers `finding.decide` from a flow; a flow now waits on it.
- IDE crate / screen: `ide-core` flow driver (the `finding.decide` wait), the inbox (questions grouped by `about[0]`, evidence and the proposed answer shown, keep needs an "answered by" reason), the IR view (questions in the margin at their element).
- IDE follow-up it closes or touches: RQ-24 (the drawer no longer lists advice).
- Acceptance: a headless flow test that answers keep and change, and sees the flow reach its one green light.
- Behaviour name: `"judge-question"`.

### RQ-26: the green-light drawer (S2-04 part)
- Engine change: S2-04 (P-A, decision 0186). S2-06 adds the evaluator's verdict and "why not yet".
- What changed: the green light's packet object has `clarified: [{by, question, answer, provenance: {kind, ref?}, ref}]` and `unread: [{ir, composition, noOrigin}]`; its text has, in order, "What the change does", "What was clarified", "What the green light does", "The policy", "What no judge read", "References". `flow.greenLightPacket` and `flow.greenLight` refuse with `packet/open-question` (exit 5) while the flow has an open question.
- Why the IDE must follow: the IDE's Result drawer renders the old packet's sections and offers to sign it whatever is open.
- IDE crate / screen: the green-light drawer (clarified items with their provenance, each linked to its question or element; what no judge read), the inbox (an open question blocks the drawer's button, and says which).
- IDE follow-up it closes or touches: RQ-24 (the drawer), RQ-25 (the questions it waits on).
- Acceptance: a drawer view-model test over a packet with every provenance kind, and the refusal shown with the open questions it names.
- Behaviour name: `"green-light-drawer"`.

---

## Appendix A. Traceability matrix

Every audit ID maps to at least one work item, a deferred follow-up, or a recorded "dropped by decision". "IDE today / Stream I" says what the audits proposed for the IDE against the old engine and what becomes of it (the IDE is not used before Stream I, OD-16).

### A.1 Correctness audit (C-n)

| Old ID | Finding (short) | Work items | Decision | IDE today / Stream I |
|---|---|---|---|---|
| C-1 | Result signed before roles checked; partial apply | S1-01, S1-02 | P-C, P-A, P-B | role pre-check dropped (no roles); partial apply impossible (RQ-09, RQ-10) |
| C-2 | In-place flow B edit overwritten; target-wide reverts | S1-05 | — | client-side protection unnecessary; snapshot kept for diff base (RQ-13) |
| C-3 | Rebase after applied Result dead-ends | S1-08 | — | rebase warning unnecessary (RQ-16) |
| C-4 | `flow.status` writes beside the queue | S1-03, S1-04 | OD-5 | polling discipline unnecessary; event-driven refresh (RQ-11, RQ-35) |
| C-5 | Stale packet deadlock; fate fixed | S1-07 | — | restage workaround unnecessary (RQ-15) |
| C-6 | Exception freeze "absorbed" lie | S1-06, S2-07 | P-G | per-file fates shown (RQ-14); cross-platform proposal (RQ-27) |
| C-7 | `ready`/`neutral` do not hold the IR | S1-09 | — | engine refusal shown (RQ-17) |
| C-8 | Worktree base/ID from wrong tree | S1-10, S6-08 | OD-14 | worktree stub (RQ-18) |
| C-9 | Intent flow stall | S1-11 | OD-9 | arrives as a question (RQ-19) |
| C-10 | One signature, counts only, G3 unbound, no link | S2-01, S2-04, S2-05 | P-A | green-light drawer (RQ-24, RQ-26) |
| C-11 | Packet text not persisted | S1-12 | OD-8 | `flow.packetText` (RQ-20) |
| C-12 | Token Result overwrites token file | S1-13 | — | engine refusal shown (RQ-17) |
| C-13 | No default change budget | S1-16, S5-07, DF-4 | OD-11 | running cost total (RQ-22) |
| C-14 | Close/park leaves orphan draft | S1-14 | OD-15 | `parked` state (RQ-21) |
| C-15 | Bytes only in per-machine cache after failed Result | S1-02, S1-00 | P-B | — |
| C-16 | `unifiedDiff` EOF; no process lock; stale-record writes; exit-4 re-run; `answerProblem` roles | S0-12, S1-04, S1-03, S1-00, S1-01 | P-B, P-C | IDE diff writer checked (I-3 item 15) |

### A.2 Scalability and SDD audit (S-n)

| Old ID | Finding (short) | Work items | Decision | IDE today / Stream I |
|---|---|---|---|---|
| S-1 | O(n²) status/workspace/cost check | S0-07, S6-07 | — | RQ-03, RQ-36 |
| S-2 | Reads block the server | S0-08 | — | RQ-03 |
| S-3 | Status writes; no lock; non-atomic; colliding IDs | S1-03, S1-04, S6-08 | OD-5, OD-14 | RQ-11, RQ-12, RQ-37 |
| S-4 | Fan-out F×R, sequential, whole-file keys | S6-01, S6-02 | — | cost preview (RQ-33) |
| S-5 | Unbounded signature scope; staged twice | S2-01, S2-04, S1-02, S6-03 | P-A (one green light; blast radius in words; cap dropped) | RQ-26 |
| S-6 | = C-1 | S1-01, S1-02 | P-C | RQ-09 |
| S-7 | Intent adequacy has no hard gate; passes need no evidence; injection | S2-02, S2-03, S4-01…S4-05, S4-11, S5-04 | P-A, P-E | RQ-25, RQ-29 |
| S-8 | Silent default key; no separation of duties | S1-17, S1-01, DF-3 | P-D, P-C (git review instead of separation of duties) | RQ-23 |
| S-9 | Env leaks into generation | S0-10 | OD-19 (`--allow-env`) | — |
| S-10 | CRLF, POSIX paths, Ubuntu-only CI | S0-14 (macOS CI), DF-1, DF-2 | OD-13 | IDE macOS-only (RQ-05) |
| S-11 | Gate inputs in local logs; Result text not kept | S1-12, S5-05 | OD-8 | RQ-20, RQ-32 |
| S-12 | Status shows unverified approvals | S0-09 | P-D | RQ-04 |
| S-13 | Unbounded `.sherpa/` growth | S6-04 | OD-19 | RQ-34 |
| S-14 | Budgets reset/unchecked | S1-16, S5-07, S6-02 | OD-11 | RQ-22 |
| S-15 | No backpressure/seq; no generated events | S6-05 | — | RQ-35 |
| S-16 | Transcript resent each turn | S6-06 | OD-1 | — |
| S-17 | Deterministic layers recomputed | S6-07 | — | RQ-36 |
| S (redaction) | Any e-mail refused | S6-09 | OD-19 | RQ-38 |

### A.3 Judges and gates audit (J-n, E-n)

| Old ID | Finding (short) | Work items | Decision | IDE |
|---|---|---|---|---|
| J-0 | Seeded suite not in repo; per-case output deleted | S0-03, S5-01 | OD-2 | — |
| J-1 | Seen-not-blocked advisory by construction | S0-04, S2-02, S3-02 | OD-7 / P-A | RQ-02, RQ-25 |
| J-2 | Coverage advisory, filed on file ID | S2-03 | P-A | RQ-25 |
| J-3 | Trace sees prose of ~22% of elements | S2-04 ("what no judge read"), S4-02 | — | RQ-26 |
| J-4 | Probe has no brief; readings not independent | S4-02, S4-09, S4-11 | P-E | — |
| J-5 | Reviewer's G0 case caught by linker | S0-06, S4-07, E7 | OD-12 | — |
| J-6 | Compositions unjudged | S4-05, S2-04 | — | RQ-29 |
| J-7 | Case classification impossible without data | S0-03, S3-01 | — | — |
| J-8 | No blocking judge for intent kinds | S4-01…S4-05 | — | RQ-29 |
| J-9 | Programmatic replacements | S4-01…S4-06 | — | — |
| J-10 | Effort cap, no samples/aggregate | S0-05, S4-12 | P-F | RQ-31 |
| J-11 | Reviewer placement | §8.3-8, E7 | OD-12 | — |
| J-12 | Suite too small | S5-01, S5-02 | OD-2, OD-18 | — |
| J-13 | What reaches the signer | S2-02, S2-04 | P-A | RQ-25, RQ-26 |
| J-14 | 11 Dec acknowledgement not implemented | S2-01 (one green light after high-confidence iteration) | **P-A replaces the rule** | RQ-24 |
| J-15 | Digest + acknowledgement design | S2-04 (packet reshaped); acknowledgement/sub-signatures **dropped** | P-A | RQ-26 |
| J-16 | Verdict cache per machine | S3-05 | — | RQ-28 |
| J-17 | Other stochastic layers | S4-08 | — | RQ-28 |
| J-18 | Reviewer lacks brief, probe-reading | S4-07 | — | — |
| J-19 | Verify labels guesses verified | S0-11 | — | — |
| J-20 | Harness skips layered order | S0-03 | — | — |
| J-21 | `elementHashOf` by last segment | S0-11 | — | — |
| J-22 | `maxTokens` hard cap with effort | S0-05 | — | — |
| E0–E9 | Experiment matrix | §8.4 (plus E10), S3-01, S3-02, S4-10, S5-03 | OD-1, OD-12, OD-18 | — |

### A.4 Work items of the first version of this plan, dropped or moved by the decisions

| Old item | Now | Why |
|---|---|---|
| S1-01 "check every approval's role before signing" | S1-01 "remove roles" | P-C |
| S1-02 "copy files before the Result; freezes not undone" | S1-02 "stage then swap, or nothing" | P-A, P-B |
| S1-16 "default change budget" | S1-16 "cumulative cost visible", S5-07, DF-4 | OD-11 |
| S1-17 "no silent default key" | S1-17 "approvals as recorded acts; SSH opt-in" | P-D |
| S0-13 "line endings and paths" | DF-1 | OD-13 |
| S0-14 "CI on macOS and Windows" | S0-14 macOS CI; DF-2 | OD-13 |
| S2-01 digest | S2-04 green-light packet | P-A |
| S2-02 acknowledgements | dropped | P-A |
| S2-03 sub-signatures for exception IRs | dropped | P-A |
| S2-04, S2-05 bind G3, link approvals | S2-05 | P-A |
| S2-06 cap on artifacts per signature | dropped | P-A |
| S2-07 measure the person | S2-08 | — |
| S3-03 routing | S2-02 | OD-7 |
| S3-04 coverage at element | S2-03 | OD-7 |
| §6.1 twelve interim IDE guards | dropped (IDE not used before Stream I) | OD-16 |

### A.5 Repository follow-ups and Appendix A of `docs/sherpa.md` that interact

| Source | Item | Work items / decision |
|---|---|---|
| `docs/followups.md` | Real signatures, solo mode, sample's signed state, `Q-1` | P-D (S1-17), OD-4 (S0-15, S5-08), DF-3 |
| sherpa.md App. A suspect 1 | Intent flow stall | S1-11, OD-9 |
| sherpa.md App. A suspect 2 | `made` "recorded as it freezes": only in memory | S0-17 (text), S1-03 (code) |
| sherpa.md App. A #7 | `changeBudget` ignores high-risk pair | S1-16 (consistent when caps configured), OD-11 |
| sherpa.md App. A #17 | G3 reviewer for lowered risk | OD-19: G2-only until E7 |
| sherpa.md App. A #21 | Packs 0.4.0 not bumped | S5-08, OD-19 |
| sherpa.md App. A #23 | Project profiles not in fingerprint | S0-19, OD-19 |
| sherpa.md App. A #25 | `park` = `close` | S1-14, OD-15 |
| sherpa.md App. A #30 | `policy.show` not a read | S0-16 |
| sherpa.md §11.3 | Freeze proposal "awaits approval" (stale vs 0165) | S0-17, OD-4 |
| Freeze proposal | Markdown view hides error field descriptions | S4-09 |
| Freeze proposal | What a cancelled port call throws (pack question) | S4-06, S2-07 (pack-extension path) |
| `docs/ide/plan.md` §11 | Engine follow-up candidates 1–13 | S6-05 (1, 6), S1-12 (1b), S6-10 (2–5, 7, 12, 13), DF-2 (10), S0-16 (11), S1-11 (9) |
| `docs/ide/plan.md` D5 | Three platforms in v1 | I-1 (macOS-only), DF-2 |
| `docs/ide/followups.md` F-10 | Spawned engine cannot run stand-in tools | S7-R0-02, RQ-43 |
| `docs/ide/followups.md` F-11 | No distinguishable engine version | S6-10 in Rust (OD-25 move 4, OD-29), RQ-42 |
| `docs/ide/followups.md` F-12 | `npx tsx` orphans the server | obsolete with S7 (no Node); I-3 item 18, RQ-46 |
| `docs/ide/followups.md` F-25 / refinement Q-9 | Engine start and first reads 2–3 s; first-open budget missed | S7 (native binary; measured at S7-R8), RQ-41 |
| `docs/ide/followups.md` F-26 | No installable engine for the packaged IDE | S7-R9 (one binary), RQ-40 |
| `docs/ide/followups.md` F-05 / refinement Q-11 | Polling watcher; idle CPU of `--watch 2` | S7-R8 (watcher ported, optional FSEvents trigger), RQ-47 |
| `docs/ide/design-alignment.md` (I10) | Design alignment done on `ide/main` before Stream I | §6 intro, I-0, I-2, I-4 (I10 acceptance re-run) |

### A.6 New findings of the lead pass

| ID | Finding | Work items |
|---|---|---|
| N-1 | Sample parks from 2026-12-24 under the real clock; no clock override for `serve` | S0-15, S1-17, OD-4 |
| N-2 | `policy.show` read in the write queue | S0-16 |
| N-3 | Seeded suite outside the repository | OD-2, §0.2-8 |
| N-4 | Two numeric `nextId`; `listChanges` accepts only `CH-<digits>` | S6-08 |
| N-5 | Any schema change blocks every role until a G0 re-accept | §8.2 |
| N-6 | Markdown view drops error field descriptions | S4-09 |
| N-7 | IDE plan's rules encode C-4, C-5, S-2, C-1; v1 targets three platforms | I-1, I-3 |
| N-8 | Projects keep their own pack copies (`.sherpa/packs/<t>/`) whose `pack.yaml` runs `.mjs` scripts through `{node}` | S5-08 changes the engine's packs and the sample's and fixtures' copies directly (OD-30: no legacy handling) |
| N-9 | The plan's ID example `CH-01JF8Q` is a 6-character ULID prefix: time only, 2^20 ms ≈ 17.5-minute buckets (computed; the architecture proposal's "4.4 minutes" is off by 4×); records created within one bucket collide, even on one machine | S6-08 (length note), OD-24 |
| N-10 | `cel-core` 0.5.1: the evaluator matches cel-js on 11,518/11,518 sample evaluations, but the checker refuses `list[0].field` when the list is `dyn` (36 evaluations) and maps print sorted (insertion order needed for `vectors.json`) | S7 architecture (vendored with two patches), S7-R2, SR-3 |
| N-11 | `hook install` writes the Node path into `.git/hooks/pre-commit` as its fallback (`api.ts:632`) | S7-R0-11 (`{sherpa}`); no advice for old hooks (OD-30) |
| N-12 | Process-global state makes some results depend on history within one process or server lifetime (known secrets `model/redact.ts:56`, prompt cache `prompts.ts:5`, hand-record caches, compiled schemas) | S7-R0-13, SR-12 |

### A.7 The owner's principles

| Principle | Work items |
|---|---|
| P-A one green light | S2-01…S2-06, S2-08, S1-02, I-1, RQ-24…RQ-26 |
| P-B everything resumable | S1-00, S1-02, S1-04, S1-12, S1-14, I-3 item 6, RQ-08 |
| P-C no roles | S1-01, RQ-09 |
| P-D signatures optional | S1-17, S0-09, RQ-23, DF-3 |
| P-E independent evaluator | S2-06, S4-11, E10, E9, S5-06 |
| P-F model tiers | S4-12, §8.1, RQ-31 |
| P-G cross-platform before exceptions | S2-07, S1-11, S1-14, RQ-27 |

### A.8 Wave S7 (Rust rewrite) traceability

Sources: the architecture proposal ("sherpa in Rust: target architecture and technology mapping", 2026-12-14) and the migration proposal ("migration strategy, equivalence proof, tests, cutover and cleanup", 2026-12-14), both written for the owner outside the repository; the S7 lead pass (spikes re-run 2026-12-14). Every proposal element maps to an S7 item, an RQ, an open decision, or a recorded refusal.

| Proposal element | S7 item / decision | Note |
|---|---|---|
| Strategy: vertical slices + differential dual-run (migration §2); production strangler, FFI/NAPI, big-bang refused | S7-H, slices R1–R9; NNNN-rust-rewrite-strategy | the strangler survives only as the mixed-chain test device |
| R0 oracle hooks R0-1…R0-11 (migration §3) | S7-R0-01…S7-R0-11 (R0-08, R0-09, R0-10 relocated; see below) | R0-12 (`assembly` group) and R0-13 (determinism inventory) added from the architecture proposal's R4 and the migration proposal's K19 |
| Differential harness, N1–N12, corpora C1–C9, mixed chains, shadow mode, bug-for-bug (migration §5) | S7-H | adopted, then reshaped by OD-30: behaviour compared after parsing, N1–N13, mixed chains dropped |
| Test inventory, layout, lifting, parity ledger and targets (migration §6) | §5.4 "Test porting and the parity metric" | 11 audit tests and all S0–S2/R0 tests must be `rust`; S3–S6 tests born in Rust |
| Go/no-go (migration §9.3) | §5.4 go/no-go items 1–11 | reshaped by OD-30: no byte identity, no legacy inputs, no IDE gate |
| Cutover and cleanup inventory (migration §8) | S7-R9, §5.4 inventory | `test/fixtures/` kept in place; history under `docs/` untouched |
| CI (migration §10) | §5.4 "S7 CI" | plus `cargo xtask ci` because the session never pushes |
| Effort and risks (migration §9) | §5.4 "Effort", SR-1…SR-18 (SR-13 dropped by OD-30, SR-19 by OD-31) | ≈ 47–60 session-days after OD-30 |
| Workspace at the root with the IDE (architecture §2.1) vs separate engine workspace (migration §1, §6.2) | OD-20 | root engine workspace excluding `ide/` in S7; unification in Stream I (RQ-48) |
| Shared `sherpa-protocol` (architecture §3.6) vs `rpc.describe` snapshot unchanged (migration §7.1) | OD-21, RQ-45 | shared crate in Stream I; S7 keeps `rpc.describe` equal as data |
| One `sherpa-engine` crate because of import cycles (architecture §2.2) | §5.4 "Crates" | slices are work units, not crates |
| YAML: own eemeli-compatible emitter (both); Document round-trip port (architecture §4.4) | `sherpa-yaml`, S7-R1, S7-R2 | **dropped by OD-30**: any deterministic emitter; a comment-preserving IR editor designed for Rust |
| Operation-log epoch fallback (architecture §6.3) | OD-26 | **superseded by OD-30**: old logs dropped or regenerated |
| CEL: `cel-core` check + eval behind a facade (architecture §4.2) vs an engine-owned implementation as fallback (migration K1) | `sherpa-cel` (vendored `cel-core`), S7-R2, NNNN-cel-profile | evaluator parity verified by the lead pass; own implementation only if R2 fails |
| Regexes: `regex` for CEL with an RE2 tightening (architecture) vs `regress` for every data pattern (migration K6) | §5.4 libraries | `regress` for all data patterns: no behaviour change in S7 |
| ICU4X collation (architecture §4.1) vs removing `localeCompare` in R0 (migration R0-7) | S7-R0-07, OD-28 (as amended by OD-29 and OD-30) | deterministic code-point order |
| G0 sample: embed vs `--engine-root` (architecture §5.4) | OD-23, S7-R6 | embed + override |
| Pack `.mjs` → `{sherpa} pack-tool` (architecture §4.11) vs POSIX `sh` (migration R0-8) | S5-08 (Rust), OD-22, OD-29 | built-in tool written in Rust; project copies handled (N-8); Node removal step (b) |
| Stored oracles `vectors.json`/`walks.json` byte identity (both) | S7-R3 acceptance, go/no-go 3 | **as data** (OD-30); Rust rewrites the files at R9 |
| G0 fingerprint ignores engine code (architecture R4) | S7-R0-01, S7-R6 (`assembly` group in Rust), S3-01 (G0 accepted on Rust) | prompts compared as content (N13) |
| ULID collision remark (architecture §4.1) | S6-08 note, OD-24, N-9 | bucket is 17.5 min, not 4.4 |
| SSH: in-process verify (architecture §4.1) vs keep `ssh-keygen` (migration K9) | §5.4 libraries | subprocess in S7; in-process after cutover |
| IDE changes (migration §7, architecture §3.6) | RQ-39…RQ-48, Stream I §6 | — |
| Decisions to record (migration §12) | §5.4 "Decisions to record" 1–12 | — |
| Order of the rewrite within Stream S (both proposals assumed after S6) | **OD-29**: S0 → S1 → S2 → S7 → S3 → S4 → S5 → S6 → Stream I | oracle at S2 + R0; S3–S6 in Rust only; harness tooling ported in S7-R7; Node removal split into (a) R9 and (b) S5-08 |
| R0 items that moved | R0-08 → S5-08 (Rust); R0-09 → S2; R0-10 → S6-10 (Rust) | OD-25, OD-29 |
| Compatibility and byte identity across the cutover (both proposals) | **OD-30** | removed; behaviour compared after parsing; sample and fixtures regenerated by Rust at R9 |
| Canonical-hash parity (architecture spike A) | **OD-31** | kept: hashes identical across engines; formatting free |
| IDE scratch-merge checks during Stream S (plan §2.2-7…9) | **OD-31** | removed; Stream I builds and validates the IDE |

---

## Appendix B. Verification log (lead pass, 2026-12-14, `e4fdcfd`)

"Synthesis" below means a first-pass summary written by the coordinating session before this plan; it is not committed. The three reports it summarised are in `docs/followup/audit/`.

**Method.** Read every High/Critical READ or INFERRED finding at its cited file:line in the read-only snapshot; re-ran the 11 audit tests in the correctness working copy (`npx vitest run test/audit/correctness.test.ts`: **11 failed of 11**, 229 s, each printing the expected wrong state); ran one new no-model script (N-1). No model was called.

### B.1 Confirmed (no change)
- **C-1/S-6** at `change/result.ts:393-404` (signature by `changeRoles`/owner, record saved `applied: false`, then `carry`) and `approvers.ts:138-153` (port G2 only `port-owner`). TEST.
- **C-2** at `generate/implement.ts:383-410` (holds only `person|needs-revalidation|in-change`; `edited` falls to the cache branch) and `result.ts:182,233` (target-wide `restoreDrift`). TEST.
- **C-3** at `change/base.ts:89-110` (voids all Result approvals) and `:141-157` (rebase to `scenarios`). TEST.
- **C-4/S-3** at `server/rpc.ts:249-256,1030`, `api.ts:1260` → `base.ts:116-134`. S-3's race, labelled INFERRED there, is **TEST** (test C-9).
- **C-5** at `flow/flow.ts:129,266,409,427-433`. TEST.
- **C-6** at `backport/loop.ts:384-393`, `result.ts:93-96,178-182,345`. TEST.
- **C-10** at `result.ts:152` (G2 bound to packet hash) vs `:262-272` (G3 bound to code hash only, packet produced at apply). READ.
- **C-13/S-14** at `api.ts:1013-1019,1307-1315`, `change/session.ts:117-122`; the sample config has `budgets: {run: 5, ir: 2, gate: 1.5}` and no `change`. READ.
- **J-1** at `gates/findings.ts:62-78` (dedupe first; severity rule), `gates/g2.ts:225,254-255,280,309`, `gates/risk.ts:64-73`. READ.
- **J-2** at `g2.ts:261-283` (features only, `element: file.id`, `blocks: false`). READ.
- **J-10** at `schemas/config.schema.json:397-401`, `model/types.ts:39`. READ.
- **S-1** at `metrics.ts:155-158` (`allQuestions` per IR). Also found: `flow.status` itself reloads through `reviserQuestions` (`flow.ts:216-221`) and the cost check runs full `metricsOf` (`api.ts:1016,1311`) although a per-change cost function exists (`change/change.ts:265-273`). Added to S0-07.
- **S-8** at `signing.ts:87-89` and `api.ts:1285-1289`. READ.
- **S-9** at `settings.ts:163-169` (only `identity` needs the override flag). READ.
- **S-12** at `api.ts:452` and `metrics.ts:193`. READ.

### B.2 Corrected
- **C-7 fix.** The audit proposed adding `token` to the holding states; `token` already holds (it is not in `SETTLED = ["ready","neutral","closed","done"]`, `backport/change.ts:23`). The fix is to remove `ready` and `neutral` from the "no longer holds" set (S1-09).
- **`docs/sherpa.md` Appendix A, suspect 2** says `signResult` now records `made` "man mano". It does so in memory; the record gets `made` only at the end or in the catch (`result.ts:406-428`). That is exactly why C-4 can void a running Result. Doc corrected in S0-17, code in S1-03.
- **Synthesis: "approve the sample freeze proposal".** Already approved (0165, "approved as written"); what is open is **executing** the freeze, which 0165 ties to real keys. Reframed as OD-4. `docs/sherpa.md` §11.3 is stale on this point.
- **Synthesis: "fate of the Fable reviewer" as an open decision.** 0165 decided it stays until re-measured with more high-risk cases; the open decision is E7's rule (OD-12).
- **Severity of S-6** raised from Medium-High to High (merged with C-1, reproduced).
- **S-4's cost framing.** The F×R coverage growth is a **time** problem (≈ 42 h per sweep at ~4 s/call) more than a money problem (≈ $5 of Haiku); the "$160 / 35 h first freeze of a 60-file app" is an order-of-magnitude extrapolation from one 4-file E0 run. Kept High for time, labelled INFERRED.
- **Reviewer cost share.** S-4 applies the harness's 58% share to production; in production the reviewer runs after the verifier and probe layers pass, about once per near-final hash (J-11). The harness share is right for measurement, overstated for production.
- **Seen-not-found count.** J-1 uses 13 (run 3: 35 − 22); report-m9 §8.4 says 12 because it was written for run 2 (35 − 23). Both right for their runs.
- **Finding vs test IDs.** The correctness audit's test IDs differ from its finding IDs (test C-4 = finding C-6, C-7 = C-5, C-8 = C-3, C-9 = C-4, C-10 = C-7, C-5 = C-8, C-3 = C-9). The synthesis used finding IDs correctly; Appendix C renames the tests to finding IDs on adoption.
- **Held-out rule.** The judges audit's J-7 table names individual seeded cases; this plan reproduces none of them and uses counts only.

### B.3 Dropped
- Nothing High was dropped. Two synthesis IDE guards were reworded: "call the role check client-side" became "derive every role from the packet" (no such client-side engine call exists until S1-01 adds `waiting.roles`).

### B.4 Accepted without re-running (stated as such)
- **J-5** (MEASURED by the judges audit with `scratch/case-check.ts`), **S-2**, **S-10**, **S-13**, **S-1 timings**, **J-12 statistics** (Wilson 22/40 → 0.40–0.69 re-computed by hand: consistent). Not re-run here.

### B.5 Added (gaps none of the three audits covered)
- **N-1** (MEASURED, script `park.ts` calling `allQuestions`/`checkWaiting` on the sample): `Q-1` is `open` through 2026-12-23 and `parked` from 2026-12-24 (`parksAt=2026-12-24`); `checkWaiting(notes.feature)` then throws "notes.feature is parked: Q-1 had no answer by 2026-12-24". `gateApprove`, `irFreeze`, `irRevise`, `scenarioPropose` call `checkWaiting` (`api.ts:175,212,218,317`). Engine tests use a fixed `NOW` (`test/ide-client.test.ts:49`); real-clock `sherpa serve` has no override.
- **N-2…N-7** as listed in A.5, each verified by reading (`eval/run.ts:74-87,124` for N-5; `backport/change.ts:210-222` and `change/change.ts:165-168` for N-4; `docs/m9/sample-freeze-proposal.md` "engine gap found on the way" for N-6; `docs/ide/plan.md` §3 rules 5, 7, 10 and §7.4 for N-7).

---

### B.6 After the owner's decisions (2026-12-14)
The verification above is about the code at `e4fdcfd` and stands. The decisions change several **fixes** the audits proposed, not their findings: C-1 is still a real defect (partial apply under a signature), now fixed by removing roles and making the apply transactional; C-10/J-13/J-14 are still real (a count-only fan-out under one signature), now fixed by the single green light after high-confidence iteration; S-8 is still real (silent default key), now fixed by optional signatures. The reports in `docs/followup/audit/` are historical and are not edited.

## Appendix C. The 11 audit tests and how to adopt them

The file is committed with this plan as `docs/followup/audit/correctness.test.ts` (an unchanged copy of the correctness audit's working file; outside `test/`, so it does not run in CI). It uses the harness of `test/change.test.ts` (scripted provider, stand-in Xcode/Gradle, throwaway keys via `test/support/signers.ts`), needs `ssh-keygen`, runs in ~4–5 min, calls no model. Each test asserts the behaviour the engine **should** have and prints a `[C-n]` line with the observed state. Its imports are relative to `test/audit/` (`../../src/...`, `../support/...`), which is why it is adopted by copying it there.

| Test title ID | Finding | What it asserts | Turns green with | Observed on 2026-12-14 |
|---|---|---|---|---|
| C-1a | C-1 | today: token Result by the iOS expert refused before anything is signed or written. **Rewrite (P-C):** a token flow by any person applies fully (both targets, all verdicts) or, with a failure injected in the second target's generate, changes nothing | S1-01, S1-02 | signed record left; Android Kotlin changed; iOS G3 recorded; then role error |
| C-1b | C-1 | today: backport Result by the iOS expert refused before signing. **Rewrite (P-C):** a backport flow by any person reaches `done`; with a failure injected after the first freeze, nothing is applied and the flow is back at iteration | S1-01, S1-02 | signed record left; G2 role error |
| C-2a | C-2 | `generate` during an open in-place flow B keeps the edit | S1-05 | edit overwritten from cache; `diff.patch` still has it |
| C-2b | C-2 | a `discarded` Result reverts only its own files | S1-05 | unrelated edit on the same target reverted |
| C-4 | **C-6** | exception `freeze` on code with no draft does not silently revert / packet tells the truth | S1-06 | packet "absorbed", 0 G2, edit reverted |
| C-7 | **C-5** | after a stale-packet refusal the flow can restage and be signed | S1-07 | `waiting` keeps the stale hash; `flow.next` runs nothing |
| C-8 | **C-3** | a spec flow rebased after its applied Result can be finished | S1-08 | dead end at revise; frozen G2 approvals in `voided/` |
| C-3 | **C-9** | intent flow with no kept scenario waits for a person | S1-11 | `waiting: null`; every `flow.next` throws |
| C-5 | **C-8** | worktree flow not behind at start; distinct CH-n in the main tree | S1-10 | behind at once; `CH-1` handed out again |
| C-9 | **C-4** | `flow.status` during a signed Result changes nothing | S1-03 | behind, Behavior deleted, Result "voided" then completed |
| C-10 | **C-7** | a flow at `ready` holds its IR | S1-09 | second flow opened on the same draft |

**Adoption (S0-02):**
1. Copy `docs/followup/audit/correctness.test.ts` to `test/audit/correctness.test.ts` (leave the `docs/` copy unchanged).
2. Replace the header comment's reference to the audit report path (`/home/claude/reports/correctness.md`) with `docs/followup/audit/correctness.md` and `docs/followup/plan.md` (Appendix C), and the decision that adopts the tests.
3. Rewrite C-1a and C-1b as in the table above (their premise, roles, no longer exists under P-C); keep their `[C-1…]` log lines. Tests that sign with throwaway keys keep doing so until S1-17; then they run with `signing: none` (one variant may keep `signing: ssh`).
4. Tests that name the Result keep their assertions through S1; when S2-01 lands, update the acts they drive (`flow.approve` → `flow.greenLight`, Behavior/G1 confirmations as answers) without weakening what they assert.
5. Rename each `it` title so its ID is the **finding** ID (column "Finding"), keeping the old test ID in parentheses, e.g. `it.fails("C-6 (audit test C-4): exception freeze …")`; rename the `[C-n]` log prefixes the same way.
6. Change each `it(` to `it.fails(` with a comment `// fixed by S1-nn; flip to it() in that commit`. `it.fails` passes while the behaviour is wrong and fails as soon as it is right, so a fix cannot land without flipping it.
7. Keep `LONG` timeouts per test; if CI time is a concern, run `test/audit/` as its own CI step. Do **not** use `it.skip`: a skipped test does not tell you when it starts passing. Use `it.skip` only for a test that cannot run in CI (none of the 11 should need it).
8. The upstream `it.skip` for the stalled intent flow (`test/change.test.ts:572`) is superseded by audit test C-9's finding (test ID C-3): flip both in S1-11.
9. Run `npx vitest run test/audit/correctness.test.ts` and record "11 expected failures" in the S0 report.
