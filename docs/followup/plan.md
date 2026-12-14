# sherpa follow-up: close the audit gaps, refine the engine, then re-align the IDE

**Status:** owner decisions recorded 2026-12-14 (§9, all 19 answered). **Owner:** William (mobliam). **Written against:** repository `Artides/Sherpa`, branch `develop` @ `e4fdcfd`, protocol 1.1.0, decisions up to 0172.

**Where this lives in the repository** (the first commit of the session puts it there, §0.3):
- this plan: `docs/followup/plan.md`;
- the three audit reports: `docs/followup/audit/correctness.md` (C-1…C-16), `docs/followup/audit/scalability-sdd.md` (S-1…S-17), `docs/followup/audit/judges-gates.md` (J-0…J-22, experiments E0–E9);
- the 11 failing tests that reproduce the correctness findings: `docs/followup/audit/correctness.test.ts` (outside `test/`, so they do not run in CI until adopted per Appendix C).

**The audit reports predate the owner's decisions.** They are kept unchanged as historical evidence. Where a report recommends something a decision has since replaced (role checks, per-element acknowledgement, several signatures per flow, a default spend cap, Windows in v1), **this plan wins**. Appendix B records the lead architect's verification of the reports against the code.

This file is both the plan and the brief for the session that executes it. **If you are that session:** read §0 to §3 before anything else, then do what §0.4 says. You start **after** the Rust IDE of `docs/ide/plan.md` has been implemented (fully or in part) in the `ide/` workspace of the same repository, on its own branch.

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
| OD-11 | **No default spend cap** for now; cumulative cost visible; measure costs on real app cases, then decide | S1-16 rewritten; new S5-07 |
| OD-13 | **macOS only** for now (engine and IDE); Windows and Linux are follow-ups | macOS CI added (S0-14); Ubuntu job kept; CRLF/paths/Windows moved to §5.8 (deferred); Stream I restates IDE v1 as macOS-only |
| OD-14 | Collision-free **ULID-based** IDs for new records (e.g. `CH-01JF8Q`); old IDs valid; titles always beside IDs | S6-08 |
| OD-16 | The team does **not** use the IDE before Stream I is done | §6.1 rewritten (no interim patch) |
| OD-17 | **One merge at the end** of Stream S, by the owner | §0.3 |
| OD-19 | All small defaults accepted (env override only with `--allow-env`; high-risk review G2-only until E7; project profiles in G0's fingerprint; packs 0.4.0 with the next sample freeze; `sherpa gc` 30 d / 2 GB cache, 90 d run logs; per-project e-mail allowlist) | S0-10, S0-19, S5-08, S6-04, S6-09 |
| T1 | Confirmed: brief (G1), Behavior and intent signatures and G3 approvals become recorded answers / program verdicts; **release (G5) keeps its own act**; one green light **per attempt** (a failure after it returns to iteration and needs a new green light) | S2-01, S2-05 |
| T2 | Confirmed: hand code the model would rewrite becomes a **question** that returns the flow to iteration (keep / accept regeneration / adapt), then a new green light | S2-05 |
| T3 | `Q-1` (sample only, not a tool defect): the owner's answer is the default, **"No, archived notes are not shown anywhere."** Record it as the first act possible | S0-15 |
| T4 | Confirmed: the session never gives the real sample's green light (owner does, S5-08); G0 accepts only on copies; the sample's old unsigned approvals are not counted; the port-owner sign-off for L4 ports (0080) is removed with the roles | §2, S1-01, S5-08 |
| T5 | Confirmed: breaking changes grouped in **protocol 2.0.0**; the 1.x IDE does not connect until Stream I is done | §2, I-2 |
| T6 | Confirmed: a decision file records the owner's **standing go-ahead** for real-model runs, scope: measurement/improvement experiments only, on copies only; reaching the subscription limit pauses the work | §2.1-10 |
| T7 | Independent evaluator: **another Claude tier in a clean context** for now; an external provider is a follow-up evaluated with E10 | S4-11, §8 |
| T8 | Suite lives at `~/Projects/sherpa-blind/` on the owner's Mac (outside the repo). New cases are written by a **model of another family** from `docs/followup/suite-generation-prompt.md`, placed in `sherpa-blind/x/`, checked with `f/tools/check.ts` and split by seed without printing content; scoring of held-out is count-only by the harness (0108). Owner-written domain cases are not required | S5-01 |
| T9 | **The user never edits the IR** (14 December): an IR change is only the result of one of the two flows. The IDE shows the IR read-only and hides the element edit (IDE plan 0.4 point 9). Engine side to decide in Stream S: remove or restrict `ir.edit` and flow A's direct-edit entry (`ir.bump` + `ir.edit` → `flow.start {ir}`). Rename and quick-fixes become spec flows (owner, 14 December): the preview stays, the act starts a spec flow, and the engine applies the refactoring deterministically inside it (no model), then gates and the single green light | S1-18 |

---

## 0. How to start

### 0.1 Role

You are a senior software architect and TypeScript/Rust engineer. You work on **sherpa**, the headless engine (`src/`, TypeScript, CLI plus `sherpa serve` JSON-RPC), and then on **sherpa IDE** (`ide/`, Rust), which is only a client of the engine. Your job, in this order: (1) **Stream S**: close the gaps the audits found in the engine and bring it to the owner's principles P-A…P-G (§2.1), wave by wave; (2) **Stream I**: once Stream S is closed, align the IDE with every engine change and fix the IDE's own flaws. The name is always written lowercase: sherpa.

### 0.2 Preconditions (check them; report each as true/false before any code)

1. The IDE exists. `ide/` holds a Cargo workspace; `docs/ide/plan.md`, `docs/ide/followups.md`, `docs/ide/decisions/` and `docs/ide/reports/` exist. Find the IDE branch (the IDE plan names it `ide/main`), note its head commit, and whether the owner merged it into `develop`.
2. Read, in this order: `CLAUDE.md`; this file in full; the three reports in `docs/followup/audit/` (remember they predate the decisions); `docs/ide/plan.md`; `docs/ide/followups.md` (every `F-nn`); the IDE milestone reports in `docs/ide/reports/`; the **actual code** under `ide/` (at least `sherpa-protocol`, `sherpa-client`, `ide-core`: the flow driver, the refresh logic, the signing view-model, the snapshot logic of the editor, the `FakeEngine`); `docs/ide-guide.md`; `docs/protocol.md`; `docs/followups.md`; `docs/sherpa.md` §5, §6, §9, §11 and Appendix A (Italian; where it and `src/` differ, `src/` is right).
3. Build a table **"IDE milestones and guards"**: for each IDE milestone I0–I9, done / partial / not started (from its report and the code); and for each IDE guard listed in Appendix A (column "IDE today / Stream I"), whether the IDE implements it, where (file:line), and with which test. This table drives Stream I.
4. `git status` is clean on `develop`, and `develop` is up to date with its remote (`git fetch` then compare; do **not** pull into a dirty tree).
5. Toolchains (macOS is the reference platform, OD-13): Node ≥ 22 and `npm install` succeed; `npm run typecheck && npm test` passes on `develop` as it is (note any test that only times out on a slow machine, as the audits saw with two tests of `test/change.test.ts`); `ssh-keygen -Y` works (the current signing tests need it until S1-17 makes signing optional); `cargo build` and `cargo test` pass in `ide/` on the IDE branch. Record versions.
6. **The date, and the sample's parking.** The sample's brief question `Q-1` **parks every IR of `examples/notes` from 2026-12-24** under the real clock (verified, Appendix B, N-1). Engine tests use a fixed `NOW` and are not affected; a real-clock `sherpa serve` on a copy of the sample (the IDE's live tests, demos, the experiments of §8 if run on the real clock) is. Check today's date, whether the owner has already answered or reopened `Q-1`, and whether this has bitten the IDE's tests. S0-15 is the first item you implement.
7. Highest decision number: `ls docs/decisions | sort | tail -1`. It was `0172` when this plan was written. Your decisions take the next free numbers. The first one you write records the owner's answers of §9 (one file per principle P-A…P-G, or one file for all, citing §9).
8. **The seeded suite** (outside the repository, OD-2): ask the owner where the tuning + sound part is and how the blind runner for held-out cases is reached. You never receive held-out content.

### 0.3 Git rules

- Cut **`sherpa/followup`** from up-to-date `develop` for Stream S. All of Stream S lives on it.
- **One merge, at the end (OD-17).** The owner merges `sherpa/followup` into `develop` once, after the Stream S final report. You never push, never merge into `develop` or `main`, never commit to `develop` or `main`, never force-push, never rewrite published history. Rebase `sherpa/followup` on `develop` only if the owner asks.
- **Stream I branch `ide/followup`.** Preferred: wait for the owner's merge of `sherpa/followup` into `develop`; then cut `ide/followup` from the IDE branch and merge `develop` into it locally (or cut it from `develop` if the owner has already merged the IDE there). If the owner asks you to start Stream I before that merge: cut `ide/followup` from `sherpa/followup` and merge the IDE branch into it locally. Either way, the result is never pushed or merged by you.
- One commit per coherent step (one work item, or one part of it), with the work item ID in the subject, e.g. `S1-02 (C-1): apply the green light in staging, then swap`. Cite decision numbers as the repository does ("0173: …").
- Commit with the git identity configured on the machine that runs this session (the person who runs it is the author), unless the owner says otherwise. Under P-D that identity is also what the engine records as the author of acts you perform.
- **First commit on `sherpa/followup`:** this file as `docs/followup/plan.md`, the three reports under `docs/followup/audit/`, and the audit tests as `docs/followup/audit/correctness.test.ts`, all unchanged. Adopting the tests into `test/` is S0-02. Later edits of this plan (status marks, the re-alignment queue of §12) are committed with the work they record.

### 0.4 Before you write code: what to answer

Reply to the owner with the following, then start Wave S0 unless the owner has asked you to wait (no decision is pending):

1. The precondition results of §0.2 (true/false, with evidence), and the "IDE milestones and guards" table.
2. Anything in this plan that the code now contradicts. Run `git log e4fdcfd..develop -- src schemas prompts packs` and re-check every finding whose file changed. Re-run the audit tests (Appendix C): a test that now passes means someone else fixed its finding; check and mark the item done-by-others.
3. Any owner decision recorded after 2026-12-14 (in `docs/decisions/` or this file) that changes §9.
4. Your assumptions, and the order you will take within Wave S0 (S0-15 first).

### 0.5 Reports and stops

At the end of every wave (S0…S6) and every Stream I phase, write `docs/followup/reports/<wave>.md`. **Stop for the owner** at the end of S1, at the end of S2 (the green-light redesign changes the whole flow), at the Stream S final report, at the end of Stream I, and whenever the subscription limit of OD-1 is reached. Other waves continue after their report. Each report has these sections, in this order:

1. **Done:** each work item, with its commit(s).
2. **Checks:** each acceptance criterion with the command run and what it showed (verified by running); separately, what you believe but did not run.
3. **Audit tests:** which of the 11 turned green (and were flipped from `it.fails` to `it`), which remain.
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
8. **The IDE matches the engine on macOS**: every engine change adopted, every obsolete workaround removed, the IDE's own flaws fixed.

### 1.2 In scope

- Engine: `src/`, `schemas/`, `prompts/`, `packs/`, `evals/`, `scripts/`, `test/`, `docs/` (except `docs/ide/` in Stream S), `.github/workflows/ci.yml`.
- IDE (Stream I only): `ide/`, `docs/ide/` (including restating v1 as macOS-only), the IDE's CI workflow.
- Model experiments E1–E10 on the owner's subscription (OD-1), within §8's rules.
- **Platform:** macOS is the supported platform for engine and IDE (OD-13). The existing Ubuntu CI job stays as a cheap portability signal (a suggestion of the lead pass, accepted as-is: it costs nothing to keep and catches POSIX regressions early).

### 1.3 Not in scope

- Windows and Linux support beyond the existing Ubuntu job: deferred (§5.8).
- Re-deciding owner decisions (0160, 0165, §9) unless new evidence makes you bring one back as a question.
- Spend caps by default (OD-11): only visibility now; caps are decided after S5-07 measures real costs.
- Hardware-backed keys (Secure Enclave): optional under P-D, deferred (§5.8).
- The real freeze of `examples/notes` before S5-08.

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
9. **Tests never call a real model.** Use `ScriptedProvider`, `test/support/stand-in.ts`, recorded answers (`SHERPA_RECORDING`) and the stand-in Xcode/Gradle tools. No test needs a real key (signing tests use throwaway keys, and from S1-17 most tests need none).
10. **Model use for experiments (OD-1).** Experiments that measure or improve sherpa (§8, G0 re-accepts they need, suite writing) run on the owner's subscription through the `claude-code` provider, without per-experiment approval, until the subscription limit is reached or the task ends. No API key, no batch. Record every run's notional cost (config prices), run ID and purpose in the wave report. Anything else that calls a real model (a demo, a canary on a schedule, a run on the real sample in the repository) still needs the owner's go-ahead. Never use `claude -p` yourself outside the engine's providers.
11. **Decisions are files.** Each architectural decision is `docs/decisions/NNNN-<slug>.md` (context, decision, alternatives refused and why), next free number. Cite decision numbers in code comments and commits.
12. **Generated documents are regenerated by their scripts, never edited by hand:** `npx tsx scripts/protocol.ts` for `docs/protocol.md` (`test/protocol.test.ts`), `npx tsx scripts/schema-reference.ts` for `docs/ir-reference.md` (`test/docs.test.ts`).
13. **`docs/sherpa.md` stays truthful, in Italian.** Every behaviour change updates the section that describes it, and Appendix A when a listed divergence is closed. `README.md` and `docs/ide-guide.md` (English) follow the same rule. P-A…P-G change the description of the flows (§1.3–§1.5, §2.8, §6): rewrite those sections as the items land, not at the end.
14. **The sample is not touched casually.** `examples/notes` stays frozen with its generated code until S5-08; CI's `drift`, `ir replay` and the clean-clone replay stay green. A change that would alter the sample's committed bytes is called out in the wave report with its replay result. Experiments run on copies (OD-4).
15. **Protocol versions.** Prefer additive changes (new fields, methods, capability flags: a minor bump, 0122). P-A, P-C and P-D remove or reshape methods, fields and acts (roles, `flow.approve` of Behavior/brief/Result, key handling): group these breaking changes into **one major, protocol 2.0.0**, introduced in S1/S2 and documented in a decision; the IDE (a 1.x client) will refuse to connect (`-32003`) until Stream I, which is acceptable because the team does not use the IDE before Stream I (OD-16). Keep 1.x method names as deprecated aliases only where they cost nothing.
16. **Fixes are test-driven.** A finding with an audit test is fixed only when that test turns green and is flipped from `it.fails` to `it` in the same commit (tests whose premise a decision removed are rewritten first: Appendix C). A finding without one gets a new failing test first.
17. **Say what is checked and what is assumed.**
18. **Language:** code, comments, docs, commits in English; `docs/sherpa.md` in Italian.
19. **Held-out cases are count-only.** Never read, quote, list by ID or classify a held-out case. Report held-out results as counts and intervals only.

### 2.2 The IDE impact check (run at the end of every Stream S work item)

Answer each question in the commit body or the wave report. If any answer is "yes", append an entry to the re-alignment queue (§12) — the IDE is not changed during Stream S (OD-16: nobody uses it meanwhile; Stream I drains the queue).

| # | Question | How to check |
|---|---|---|
| 1 | Did `docs/protocol.md` change? | `npx tsx scripts/protocol.ts && git diff --stat docs/protocol.md`; paste the method/field-level summary |
| 2 | Did any RPC method, parameter, result field, flag (`reads`, `long`, `signs`, `base`), event, error code or `data.exit` change, appear or disappear? | the diff of the `rpc.ts` table and of `EVENT_TYPES`; `rpc.describe` before/after (a tsx one-liner calling `describe()`) |
| 3 | Did the protocol version or a capability in `rpc.hello` change? | `rpc.ts` hello result |
| 4 | Did a behaviour the IDE relies on change, even with the same wire shape? (step order in `flow.status`, `waiting` contents, when a packet hash changes, what a refusal says, what is held or reverted on disk, which person acts exist) | read the IDE's `ide-core` flow driver and view-models against the change |
| 5 | Does `docs/ide-guide.md` still describe the engine? | update it in the same change if not |
| 6 | Which IDE guard or workaround becomes obsolete or wrong? | Appendix A column "IDE today / Stream I", and `docs/ide/followups.md` entries whose "Re-alignment" note names this behaviour |
| 7 | Does the committed `rpc.describe` snapshot of the IDE (`ide/fixtures/`) still match? | the IDE's binding test, on a scratch merge (do not commit it) |
| 8 | Would the IDE's build, tests and call-log assertions still pass against the changed engine? | on a scratch merge of `sherpa/followup` into the IDE branch: `cargo build && cargo test` in `ide/` (live suite with `SHERPA_RECORDING` and `--now`); record the result, do not commit the scratch merge. Expected to fail after the 2.0 major: record which failures the queue covers |
| 9 | Do the IDE's recorded sessions (`ide/fixtures/` traffic) still replay? | the IDE's fast suite (same scratch merge) |

**Queue entry format** (append to §12, number `RQ-nn` in order):

```
### RQ-nn: <title>
- Engine change: <work item ID and commit>
- What changed: <method/field/behaviour, before → after>
- Why the IDE must follow: <what breaks, or which guard is now obsolete or wrong>
- IDE crate / screen: <e.g. ide-core flow driver; packet drawer (7.4); sherpa-protocol snapshot>
- IDE follow-up it closes or touches: <F-nn of docs/ide/followups.md, or none>
- Acceptance: <the IDE test or call-log assertion that proves the re-alignment>
- Capability flag: <the hello capability that names the behaviour, if any>
```

### 2.3 Capability flags

S0-01 adds `capabilities.fixes` to `rpc.hello`: one stable string per engine behaviour the IDE used to guard against (e.g. `"status-pure"`, `"transactional-apply"`, `"flowb-hold"`, `"stale-packet-restage"`, `"green-light"`). Every item that changes such a behaviour adds its string and names it in its queue entry. Because the team does not use the IDE before Stream I (OD-16), the flags serve Stream I and later clients: the IDE re-aligned in Stream I asserts the flags it needs at connection, and refuses with a clear message if one is missing, instead of carrying old workarounds.

---

## 3. Context in one page

- **Today (`e4fdcfd`): two flows over one record** (`.sherpa/changes/CH-n.yaml`): A (spec → code) and B (code → spec → code). `flow.status` decides the step; `waiting` names the person act. A person signs the brief (G1), Behavior per round, the intent, and one **Result** that freezes the drafts, regenerates both targets and records every G2/G3 approval (0170, 0171). Roles (`owner`, `platform-expert:<t>`, `port-owner:<p>`) decide who may sign what; approvals are SSH-signed.
- **Target (the owner's decisions):** the same two flows and record, but **one** recorded human act per flow, the green light at the spec→code boundary (P-A), preceded by iteration in which every unsettled judge finding is a question; no roles (P-C); optional signatures (P-D); an independent evaluator decides when to propose the green light (P-E); everything resumable (P-B).
- **Gates** G0–G5 are programs with layers that stop at the first failure; judges (verifier, probe, high-risk reviewer) advise or block by rules in `src/core/gates/findings.ts` and `g2.ts`.
- **What the audits found, in one line each:** the Result is signed before its roles are checked and can half-apply (C-1); in-place hand edits are not held (C-2, C-6); `flow.status` writes during writes (C-4); the facade dead-ends (C-3, C-5, C-9, C-7, C-8); one signature covers an unbounded, count-only fan-out (C-10, S-5, J-13, J-14); "seen but not blocked" is advisory by construction (J-1); no blocking judge compares behaviour with intent (J-2…J-9); the suite is too small for the decisions made on it (J-12); reads are O(n²) and block the server (S-1, S-2); CRLF/Windows and env leaks break determinism (S-9, S-10).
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

Waves are strictly ordered: a wave starts when the one before it has its report (and the owner's go-ahead where §0.5 says stop). Within a wave, items are in a suggested order; an item may start early if its dependencies are done. All owner decisions are answered (§9), so no wave waits for one.

| Wave | Theme | Model use (subscription, OD-1; notional $) | Stop for the owner after it |
|---|---|---|---|
| S0 | No-model hygiene and measurement plumbing; defuse the sample's park first | none | no |
| S1 | Correctness, resumability, no roles, optional signatures, protocol 2.0 begins | none | **yes** |
| S2 | The single green light (P-A, P-G) | none | **yes** |
| S3 | Judge measurement (E1, E2) on a copy with the approved freeze applied | ≈ $26 | no |
| S4 | New judges, independent evaluator, model tiers, capacity experiments | ≈ $80–170 | no |
| S5 | Measurement validity, the high-confidence criterion, real cost measurement, the real sample freeze | ≈ $20–30 writing + E9 $35–130 | no |
| S6 | Scale and operations | none | **yes** (Stream S final report) |
| §5.8 | Deferred (Windows/Linux, hardware keys) | — | not in this plan's execution |

Every item below has: **Traces** (old IDs), **Problem**, **Evidence** (file:line at `e4fdcfd`; re-check before editing), **Fix**, **Acceptance**, **IDE impact**, **Depends on**, **Decision** (the §9 answer it implements, or none).

### 5.1 Wave S0: no-model hygiene and measurement (no behaviour change for users unless stated)

Do **S0-15 first** (the sample parks on 2026-12-24). Then any order that respects dependencies. Continue to S1 after the report.

#### S0-01 Capability flags for engine fixes
- **Traces:** §2.3; supports every IDE guard.
- **Problem:** the IDE cannot tell which engine flaws are fixed without guessing from versions.
- **Fix:** add `capabilities.fixes: string[]` to the `rpc.hello` result (empty at first) and to `rpc.describe`; bump protocol to 1.2.0 (minor, additive; the 2.0 major comes with S1-01/S1-17/S2-01, §2.1-15). Document the list and each string's meaning in `docs/protocol.md` (generated) and `docs/ide-guide.md` §3.
- **Acceptance:** `test/protocol.test.ts` green after regeneration; a new test asserts `fixes` is an array and that every string in it is documented.
- **IDE impact:** yes: queue RQ entry "read `capabilities.fixes`; assert the flags the IDE needs at connection" (§2.3).
- **Depends on:** none. **Decision:** none.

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
- **IDE impact:** behaviour only (faster); queue RQ "relax the debounce/refresh guard" once `capabilities.fixes` has `"reads-linear"`.
- **Depends on:** none. **Decision:** none.

#### S0-08 Keep the server's event loop free
- **Traces:** S-2.
- **Evidence:** `src/server/rpc.ts:1030` (reads awaited inline; engine functions synchronous); `tick()` `rpc.ts:922-940`; measured 9.4 s stall of a trivial call at 14 IRs.
- **Fix:** after S0-07, run `reads: true` methods that load the workspace in a `worker_threads` pool (or at least yield between files), so cancels, progress events and pings are served during a long read; `tick` skips a beat while the previous one runs. Keep result shapes.
- **Acceptance:** a server test sends `workspace.state` on a +10 synthetic project and `rpc.methods` 5 ms later; the second answers in < 200 ms; a `rpc.cancel` of a running long write is acknowledged while a read runs.
- **IDE impact:** behaviour (reads really "answer at once"); queue RQ "drop the 'engine busy' heuristics that assumed blocking" when `"reads-off-loop"` is in `fixes`. The IDE keeps its client-side timeouts.
- **Depends on:** S0-07. **Decision:** none.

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
Deferred by OD-13 (macOS only for now): see **DF-1** in §5.8. Traceability: S-10.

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
- **Fix:** remove the role model from the target design: people in an (optional, S1-17) approvers file have no roles; every act checks only that it is bound to the packet shown (and, when signing is enabled, that the key verifies). Delete role parameters from acts and from `waiting` (`who` becomes `"person"` or `"machine"`); keep reading old records that carry roles (ignore the field). Supersede 0080 and the role parts of 0046/0049/0052 in a decision. Update `docs/sherpa.md` §2.8.
- **Acceptance:** rewritten C-1a/C-1b green (Appendix C: a token Result and a backport Result started by any person apply fully or not at all; no role error exists); grep shows no role check left in `src/core`; old records with roles still load.
- **IDE impact:** yes (protocol 2.0): `waiting.who` values change; `approvers.list` loses roles; the IDE's role pre-check and "whether its role suffices" UI disappear. Queue RQ; capability `"no-roles"`.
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
- **IDE impact:** yes, large: the IDE's "never poll `flow.status` during a write" guard becomes unnecessary when `"status-pure"` is in `fixes`; `behind` may now appear in `flow.status` before the record says `status: behind` (document it: `behind` present ⇒ only `flow.rebase` is offered, as today). Queue RQ.
- **Depends on:** none. **Decision:** OD-5 (pure read).

#### S1-04 One writer at a time across processes; atomic files
- **Traces:** S-3, C-16 (no process lock).
- **Evidence:** `src/core/store.ts:57-66` (`writeFileSync` in place); no lock anywhere; CLI and `serve` can interleave.
- **Fix:** an advisory lock `.sherpa/.lock` (`O_EXCL`, PID, host, started-at; stale-lock recovery when the PID is gone) taken by every write in CLI and server; the server holds it per queued write, not for its lifetime, so a CLI can run between calls; a write that cannot take it fails with exit 4 ("another sherpa process is writing") and names the holder. `writeText` writes to a temp file in the same folder and `renameSync`s.
- **Acceptance:** tests: two processes writing concurrently serialize (one waits or gets exit 4); a killed writer leaves no truncated YAML (simulate by injecting a throw between write and rename); stale lock recovered.
- **IDE impact:** new exit-4 cause with a message; `workspace` events unchanged. Queue RQ "show 'another process is writing' with the holder; offer retry" and remove the IDE's "detect CLI by `by: outside` during a write" heuristic when `"process-lock"` is in `fixes`.
- **Depends on:** S1-03. **Decision:** none.

#### S1-05 Hold the files of an in-place flow B
- **Traces:** C-2; owner principle (memory of the bilateral flow: hand code is never overwritten without escalation). **Audit tests:** C-2a, C-2b.
- **Evidence:** flow B never calls `hand.declare` (no call from `backport/`, `change/`, `flow/`); `stateOf` gives `edited` (`generate/write.ts:147`); `Implementer.implement` holds only `person | needs-revalidation | in-change` (`generate/implement.ts:383`), so an edited model unit is overwritten from cache (`:405`); `restoreDrift(root, target)` reverts every restorable edited file of the target on `discarded` (`result.ts:233`) and at the end of `absorb` (`result.ts:182`); `diff.patch` is read only by the diff reader (`backport/reader.ts:57`).
- **Fix:** (1) `startChange` in code mode declares `change.files` as `in-change` (through the hand records, as `hand.declare` does) and every Result outcome (absorb, discard, platform-only), close and park clears them; (2) `restoreDrift` gets a `files` filter and `carry` passes `change.files`; (3) every step that reads the code (check, result-packet, result) compares the current bytes of `change.files` with the post-image of `diff.patch` and stops with `waiting {what: "unblock", why: "your edit changed since the flow started"}` when they differ (the person re-starts or confirms); (4) `generate` on a target with an open in-place flow B leaves `in-change` units alone (already true once declared) and says so in its outcome.
- **Acceptance:** C-2a and C-2b green; new tests: a Result of flow Y does not touch flow X's held file; editing the held file after start makes the next step wait with that reason.
- **IDE impact:** yes: the IDE's guards "block `generate`/other Results on a target with an open flow B" and "snapshot before any engine write" become unnecessary once `"flowb-hold"` is in `fixes` (keep the snapshot for the diff base: that is a separate need, IDE follow-up 5); new `unblock` reason to display; `hand.list` shows the files `in-change`. Queue RQ.
- **Depends on:** S1-04 (lock) recommended. **Decision:** none.

#### S1-06 Exception `freeze` tells the truth
- **Traces:** C-6. **Audit test:** C-4 (test ID) = C-6.
- **Evidence:** `decideException` sets `ready` unconditionally (`backport/loop.ts:389`); a code edit to a domain/port/composition goes to an exception at open (`loop.ts:82-87`); `fateOf` forces `absorbed` for `ready` (`result.ts:93-96`); `absorb` keeps only units whose key changed (`:178`) then `restoreDrift` (`:182`); the text says the edit is absorbed (`:345`).
- **Fix:** in `decideException("freeze")`: with no draft, set `neutral` (fate platform-only or discarded, chosen as for any neutral flow); with a draft in spec mode, set `revised` so Verify runs. In the Result object and text, list **per file** whether its bytes are kept, used as the model's starting point, or reverted (`files: [{path, fate: "kept" | "start" | "reverted"}]`, additive).
- **Acceptance:** C-6 test green (the edit is not reverted silently: either kept platform-only or the packet says "reverted" for that file); new tests for each per-file fate; spec-mode exception freeze goes through Verify.
- **IDE impact:** yes: per-file fates in the Result packet; the IDE warning "exception freeze will revert the edit" can rely on the packet once `"truthful-fates"` is in `fixes`. Queue RQ.
- **Depends on:** S1-05. **Decision:** none.

#### S1-07 A stale packet sends the flow back to restage
- **Traces:** C-5. **Audit test:** C-7 (test ID) = C-5.
- **Evidence:** `flow.ts:129` (`waiting: approve` with `asked.packet`), `:266` (`flowNext` runs nothing while an act waits), `:409` (another hash refused), `:427-433` (`asked` dropped only for a signed, partly applied Result); `signResult` refuses a changed world before signing (`result.ts:396-397`); same for G1 via `gateApprove`.
- **Fix:** in `flowApprove`, when `signResult`/`gateApprove` refuses because the staged hash no longer matches (before any signature), delete `asked` and rethrow with `data.rule: "packet/stale"`; `flow.status` then offers `flow.next` (restage). Also let `flow.next {fate}` restage when `waiting.approve === "result"` and the fate differs (the person changes their mind before signing).
- **Acceptance:** C-5 test green (after the refusal, `flow.status` has `waiting: null`, `next: "result-packet"`, and `flow.next` stages a new hash that can be signed); new tests for G1 staleness after `question.close` and for a fate change before signature.
- **IDE impact:** yes: removes the IDE workaround (advanced `flow.resultPacket` + `flow.result`) and the "restage" guard once `"stale-packet-restage"` is in `fixes`; IDE plan rule 3.7's loop ("read `flow.status` again") becomes correct. Queue RQ.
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
- **IDE impact:** yes: the IDE no longer re-stages after a restart (IDE plan rule 3.7 fallback) when `"packet-text"` is in `fixes`; new method to bind. Queue RQ.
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
- **Acceptance:** tests: with `signing: none` a flow runs to `done` with no key and no approvers file, and every act records the git author; with `signing: ssh` and no key the act is refused with exit 5 naming the setting; old signed records still verify; `Q-1` is no longer parked on `examples/notes` (if the owner gave the answer).
- **IDE impact:** yes (protocol 2.0): `key` becomes optional and meaningful only with `ssh`; `capabilities.signing` reports the project mode; the IDE drops "no approvers file → signing disabled" and the simulated-signer advice. Queue RQ; capability `"signing-optional"`.
- **Depends on:** S1-01. **Decision:** OD-10 / P-D, OD-4.

#### S1-18 No direct IR edit by a person (T9)
- **Traces:** owner decision T9 (2026-12-14); IDE plan 0.4 point 9; `docs/ide/design-alignment.md` 4b P1.
- **Problem:** the engine lets a person edit an IR element directly (`ir.edit`, recorded as theirs) and start flow A from that edit. The owner wants every IR change to come only from one of the two flows (spec: the IR writer from the brief and the intent; code: the backport from the diff).
- **Fix:** ask the owner first. The options are: remove `ir.edit` from the protocol; restrict it to the engine's own pipelines; or keep it CLI-only for maintainers. Then drop flow A's direct-edit entry, or limit it accordingly. **Rename and quick-fixes become spec flows (decided):** add a refactor intent to `flow.start {mode: spec}`, for example `{refactor: {kind: rename, element, to, derived?}}` or a quick-fix id. The engine applies it with today's `ir.rename` logic, with no model call, as the flow's IR step; then the usual gates and the single green light run. Add the dry run and derived names (IDE plan §11 candidates). Remove the direct `ir.rename` from the protocol, or keep it CLI-only for maintainers (ask the owner). Update `docs/sherpa.md`, `docs/ide-guide.md` and the protocol doc.
- **Acceptance:** tests showing a person's direct edit is refused (or limited as decided); flows A and B unchanged.
- **IDE impact:** the IDE already hides the edit (0.4 point 9). Queue an RQ to delete the unused view-model and client code and to regenerate the bindings.
- **Owner decision:** T9 (rename and quick-fix as spec flows decided 2026-12-14).

**S1 exit:** all 11 audit tests are `it` and green; `npm test`, CI commands, and the sample's replay green; stop report.

### 5.3 Wave S2: the single green light (P-A, P-G)

Goal: every flow has exactly one human approval, the green light at the spec→code boundary; everything a judge could not settle reaches the person as a question during the iteration before it; after it only programs decide. This **replaces** the audits' signer-awareness design (per-element acknowledgement, sub-signatures for exception IRs, an artifact cap per Result: old S2-02, S2-03, S2-06), which is dropped (Appendix A). Stop at the end for the owner.

#### S2-01 One human approval per flow: the green light
- **Traces:** P-A (OD-3); C-10, S-5, J-13, J-14 (one signature over a count-only fan-out); 0170/0171 (today's acts).
- **Evidence:** today a flow asks for up to five signed acts: the brief at G1 (`flow.ts:238`), the intent (`flow.intent`), Behavior per round (`flow.ts:177`), exception decisions (`flow.decide`), the Result (`flow.ts:129`, `result.ts:391-404`), plus G3 approvals recorded under it.
- **Fix:** restructure the flow facade around one act:
  1. **Iteration** (phases `interview`, `brief`, `diff`, `backport`, `ir`, `g2`): the person answers questions, states intents, confirms the brief and the scenarios; each is a **recorded answer** (P-D), not an approval. G1 becomes a program gate plus the brief's questions to the person; Behavior becomes a confirmation inside iteration (the scenarios shown, the person confirms or corrects; corrections are answers). Findings become questions (S2-02, S2-03).
  2. **The green light** (new phase `green-light`, `waiting {what: "green-light", act: "flow.greenLight", packet}`): proposed only when S2-06's criterion holds; the person gives it with `flow.greenLight {id, packet}` (a recorded act bound to the packet hash, P-D). It freezes the change's IRs (and the dependents it bumps) and authorizes generation.
  3. **After it** (phases `generate`, `g3`, `g4`): programs only (S2-05), applied transactionally (S1-02).
  Remove `flow.approve` for brief/Behavior/Result and the Result signature (keep `flow.approve` as a deprecated alias of `flow.greenLight` when `waiting.what === "green-light"`, if cheap). Migration: an open flow at `ready`/`token`/`neutral` waiting for a Result becomes `green-light`; one waiting for Behavior or G1 becomes iteration with the confirmation as a question. Protocol 2.0 (§2.1-15). Rewrite sherpa.md §1.3–1.5, §6 and the IDE guide.
- **Acceptance:** tests: flow A (new app, intent, new feature, direct edit) and flow B (backport, token, neutral) each reach `done` with exactly one recorded approval (assert on the change record and the approvals folder) and only recorded answers otherwise; migration test from a 1.x record at each waiting state; protocol regenerated.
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

### 5.4 Wave S3: judge measurement and routing

Goal: stored, replicated data on the chain, on a **copy** of the sample with the approved freeze (0165) applied (OD-4), then the offline analysis that tunes S2-02's routing. Model use on the subscription (OD-1): E1 ≈ $23 notional plus one G0 re-accept (≈ $2.4–3.1). Continue after the report.

#### S3-01 E1: full-capture replicate of today's configuration
- **Traces:** J-7, J-12, J-16; report-m9 §8.4.
- **Fix:** prepare a copy of the sample with the freeze proposal of 0165 applied (`docs/m9/proposal/clarify.ts`), `Q-1` handled (S0-15) and G0 accepted on the copy (a recorded act, P-D); with S0-03 records on, run today's chain (verifier Haiku low, probe Haiku medium, reviewer Fable high) on tuning + sound files, 5 readings (reviewer 3 on port files). Per §8 rules; report per tier as well as per model (P-F, mapping today's models to tiers).
- **Acceptance:** per-reading recall and false blocks with Wilson 95% intervals; k-of-n curves computed offline; per-class tally of what carries the seen-not-found cases (tuning only; held-out counts only).
- **IDE impact:** none.
- **Depends on:** S0-03, S0-04, S0-05, S0-06, S0-15, S0-19, G0 re-accepted after S0's schema changes. **Decision:** OD-1 (subscription), OD-4 (copy with the freeze applied), OD-2 (suite access, §0.2-8).

#### S3-02 E2: the cost and value of asking, offline
- **Traces:** J-1, E2; OD-7 (decided: route to the person).
- **Fix:** a script over E1's records computes, for each former advisory class: how many questions per file S2-02 creates, how many of them land on seeded defects (recall gained) and how many on sound files (false questions); plus dedupe "blocking wins". It proposes thresholds for which classes are always asked and which are asked only when the evaluator (S4-11) is unsure. Notional $0.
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

### 5.5 Wave S4: new judges, model and effort scale

Goal: cover the defect kinds no blocking judge looks for, then buy capacity only where it helps. Experiments run on the subscription without per-experiment approval (OD-1), pre-registered (§8.3). Any new role or prompt needs G0 cases first (0076: an unmeasured judge is advisory; under P-A an advisory judge's findings are questions).

#### S4-01 Blind-scenario judge (E4)
- **Traces:** J-9 (1), J-8 (wrong guard, missing requirement, intent contradiction).
- **Fix:** at G2, ask the scenario writer (`prompts/scenario-writer.md`, which never sees transitions or guards) for K fresh scenarios from the brief and vocabulary; run them in the interpreter; a scenario that fails on the draft is program-checkable evidence (step, expected, computed, origin decision quoted). Rule: a question to the person when ≥ 2 of K samples fail at the same element with expectations tracing to the same brief statement; a single failure is a lower-priority question (S2-02). Reuse G0 case `notes-scenario-blind`; add tuning cases of the target kinds.
- **Acceptance:** scripted tests for the rule; E4 numbers (§8).
- **IDE impact:** new finding kind with a step diff ("this scenario came from brief R-n"); queue RQ.
- **Depends on:** S2-02. **Decision:** OD-1.

#### S4-02 Intent judge (E5)
- **Traces:** J-9 (2), J-4.
- **Fix:** new role `intentJudge` (add to `ROLE_PROMPTS`, `CASE_ROLES`, config schema; declares a tier, S4-12): input brief statements + decisions + the behavior packet + the IR; output per statement `consistent | contradicts | absent` with a brief quote, a packet/IR quote and the element; both quotes checked by `containsQuote`; a verified `contradicts` may block under 0012, `absent` is a question. G0 case first. (The independent evaluator of S4-11 is a different role with a different context.)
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

### 5.6 Wave S5: measurement validity and policy

#### S5-01 Grow the suite
- **Traces:** J-12.
- **Logistics (T8, 2026-12-14):** the suite is at `~/Projects/sherpa-blind/` (`f/` = the 40 existing cases with `split.yaml`, `f/tools/check.ts`, `f/tools/split.ts`; `g/` = stream G). New defects come from a model of **another family** using `docs/followup/suite-generation-prompt.md` (Part A: 20 per plan class + 15 port-contract + up to 5 composition, ids `x-NNN`; Part B: 6 new app briefs that become independent samples for sound files). The owner hands the output over as files; it is placed in `sherpa-blind/x/cases/` without printing, checked with `f/tools/check.ts` (report pass/fail counts and failing ids with check codes only), split with a recorded seed into tuning/held-out (≈ half each, held-out ids never printed), and failing cases go back to the external chat through the owner. The executing session reads only tuning cases and sound files (0108). Owner-written domain cases are not required.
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

#### S5-07 Measure what changes cost on real app cases, then decide caps
- **Traces:** OD-11 follow-up; S-4, S-14, C-13.
- **Fix:** run a set of representative changes (new feature, intent, backport, token, neutral) on a copy of the sample and on the pilot `examples/steps` once it has IRs, on the subscription; record per change: notional cost, calls, minutes, questions asked, by step and tier. Propose cap values (or none) from the distribution, as a question in the S5 report; the owner decides; a decision file records it.
- **Acceptance:** the cost table with medians and 90th percentiles per change kind.
- **IDE impact:** none until a cap exists.
- **Depends on:** S1-16, S2-01. **Decision:** OD-11.

#### S5-08 Freeze the real sample (with the packs' 0.4.0 bump)
- **Traces:** OD-4, 0165, OD-19 (packs 0.4.0 with the next sample freeze), sherpa.md App. A #21, N-1, N-6, S4-06.
- **Fix:** on `examples/notes` itself, run the clarifications of 0165 as an ordinary flow under the new design: iteration (questions answered with the owner's approved texts), the green light given **by the owner** (the session prepares it and asks; it does not give the real sample's green light itself), apply, G3/G4 by programs; bump the packs to 0.4.0 in the same change; regenerate views (S4-09) and add port `effect` fields (S4-06). CI's drift and replay must be green after it.
- **Acceptance:** sample at domain 0.1.1, port 0.1.1, feature 0.2.1, app 0.2.1 (or later), packs 0.4.0, drift and replay clean, `Q-1` answered, no pre-M6a approval left counting.
- **IDE impact:** fixtures based on the sample must be refreshed. Queue RQ.
- **Depends on:** S1-17, S2-01, S4-06, S4-09. **Decision:** OD-4, OD-19.

### 5.7 Wave S6: scale and operations

#### S6-01 Parallel model calls with a cap
- **Traces:** S-4.
- **Evidence:** every model call awaited in a `for` loop (no `Promise.all` over calls in `src/core`); E0: 1,975 calls in 138 min (~4.2 s/call).
- **Fix:** `limits.parallelCalls` (default 4, respecting provider rate limits; `claude-code` may need 1–2), applied to independent judge calls within a layer; deterministic ordering of results and cache writes so replay is unchanged.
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
- **Fix:** drop/coalesce `log` and `progress` events past a `writableLength` threshold; monotonic `seq` on events and `rpc.since {seq}`; `generated/` and `native/` stamps behind a capability; a **`flow` event** `{id, phase, step, waiting?}` emitted whenever a flow's status changes (computed after each write), so clients need not call `flow.status` after every event.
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

#### S6-08 IDs that do not collide across branches
- **Traces:** S-3 (IDs), C-8 (reuse), N-4.
- **Evidence:** `CH-n` max+1 on local disk (`backport/change.ts:220-222` and a second copy in `change/change.ts:165-168`); `D-nnn` likewise (`spec/decisions.ts:80`); `listChanges` accepts only `^CH-\d+\.yaml$` (`backport/change.ts:213`); run logs `runs/CH-n.jsonl`.
- **Fix (OD-14):** one ID function; new change and decision records get collision-free ULID-based short codes (e.g. `CH-01JF8Q`, `D-01JF8R`; long enough that two branches do not collide in practice: check the length against the expected record count and document it); old IDs stay valid; `listChanges` and every parser accept both forms; sort by `opened`, not number; every engine text that names a change shows its title beside the ID.
- **Acceptance:** tests: two branches each create a change and merge without collision; old records still listed.
- **IDE impact:** yes: the IDE must not parse `CH-<n>` numerically (check `ide-core`). Queue RQ. **Decision:** OD-14.

#### S6-09 Redaction says where
- **Traces:** S report redaction note.
- **Fix (OD-19):** exit 5 carries `leaks: [{kind, location}]` (check it is already there); a per-project allowlist of public e-mail addresses (`redaction.allow` in `.sherpa/config.yaml`, e.g. a support address) that the redactor lets through.
- **IDE impact:** show the `leaks` field with locations. Queue RQ.

#### S6-10 Drain the IDE's engine follow-ups
- **Traces:** `docs/ide/followups.md` (every `F-nn` the IDE session wrote); IDE plan §11 candidates (rename dry run and derived names, a structure projection of an IR, a project-level place for storyboard positions, a method that serves the engine's bytes of an edited generated file, the reserved `change` parameter so one server serves a worktree, the `diff` parameter's documentation, an installable `sherpa` command).
- **Fix:** triage each entry: done by an S item above (mark it), engine change now (one work item each, same template), or a decision for the owner (add to §9). Do not implement an IDE request that conflicts with an engine invariant (e.g. the IDE writing project files).
- **Acceptance:** every `F-nn` has a status line in the S6 report.
- **IDE impact:** by construction. **Decision:** per entry.

**S6 exit = Stream S closed:** all items done or explicitly waived by the owner; every queue entry of §12 exists for every IDE-visible change; final engine report `docs/followup/reports/S-final.md`; stop for the owner, who merges `sherpa/followup` into `develop` (OD-17) before Stream I.

### 5.8 Deferred follow-ups (not executed by this plan)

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

Starts **immediately after Stream S is closed** (S6 exit, the owner's merge of `sherpa/followup`, his go-ahead). Branch `ide/followup` (§0.3). The IDE plan's rules (`docs/ide/plan.md` §0.2, §3, §10) still hold, with one change: "IDE only, do not change the engine" now means "do not change the engine **in Stream I**"; an engine gap found in Stream I becomes a new `docs/ide/followups.md` entry and a Stream S item for a later round.

### 6.1 Meanwhile: the IDE is not used before Stream I (OD-16)

The team does not use the IDE until Stream I is done; there is no interim IDE patch. During Stream S:
- the IDE branch is left as it is (no commits to it, except the scratch merges of §2.2-8, which are never committed);
- after the protocol 2.0 major (§2.1-15) the existing IDE refuses to connect (`-32003`), which is the safe failure: nobody can drive the new engine with the old client's assumptions;
- every IDE-visible engine change is recorded in the queue (§12), so Stream I starts from a complete list.

The guards the audits proposed for an IDE driving the **old** engine (Appendix A, column "IDE today / Stream I") are therefore not built; Stream I either makes them unnecessary (the engine fixed the flaw) or turns them into ordinary IDE behaviour (I-3).

### 6.2 Phases

#### I-0 Intake
- Merge per §0.3; regenerate the IDE's `rpc.describe` snapshot for protocol 2.x; run the IDE's suites; list every failure.
- Read §12 top to bottom; map each `RQ-nn` to IDE code (crate, file, test). Add any IDE-visible engine change that has no queue entry as a new `RQ-nn`.
- Report: the map, the failures, the order you will drain the queue in. **Stop** only if the IDE does not build.

#### I-1 Re-state the IDE's contract and scope
Update `docs/ide/plan.md` and the IDE's own docs to the engine as it is after Stream S and to the owner's decisions, each change citing the RQ, S item or OD:
- **v1 is macOS-only** (OD-13): D5 and every three-platform requirement (CI matrix, I0 Windows probe, packaging for Linux/Windows) become deferred follow-ups (DF-2); the IDE's CI keeps macOS (a Linux build may stay as a portability signal if cheap).
- **One green light** (P-A): the flow model (§4 of the IDE plan: "three signatures at most") becomes "answers during iteration, one green light"; the packet card becomes the green-light drawer (S2-04's content); G3 is shown as program verdicts.
- **No roles, optional signatures** (P-C, P-D): remove "People and roles", "whether its role suffices", the approvers-file gate on signing and the simulated-signer advice; the key setting matters only for projects with `signing: ssh`.
- **Resumable** (P-B): after an engine crash or restart, offer Resume.
- Rules 3.5 (read `flow.status` after every event), 3.7 (restage fallback), 3.10 (reads never block) and §5.3 (stall detection) rewritten to the fixed engine (`flow` event, persisted packets, reads off the event loop, intent stall answered by a question).
- §11 candidates done by S6-10 marked.
Record IDE decisions in `docs/ide/decisions/` (next free number there).

#### I-2 Drain the re-alignment queue
One commit per `RQ-nn` (or a coherent group): adopt the new method/field/act, refresh fixtures and recorded sessions, add or update the test in the entry's "Acceptance", and assert at connection the capability flags the IDE relies on (§2.3). Remove the code paths written for the 1.x engine (roles, several signatures, restage workarounds) instead of keeping them behind flags: the IDE supports protocol 2.x only. Mark the entry `done in <commit>` in §12.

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
10. No numeric parsing of `CH-…`/`D-…`; titles beside IDs everywhere (S6-08, OD-14).
11. Worktree flows: show the main-tree stub; open the second server from it (S1-10).
12. Redaction refusals show `leaks` with locations (S6-09).
13. The harness uses `--now` and prepares copies with `Q-1` handled (S0-15).
14. Signing UI only for `signing: ssh` projects, with the key path always explicit (P-D).
15. The IDE's own diff writer has no EOF phantom line (C-16 analogue).

#### I-4 IDE self-audit
A fresh, adversarial pass over the IDE, in the spirit of the three engine audits:
- Re-run the IDE plan's negative tests and call-log assertions against the final engine; add call-log assertions that the IDE never sends an act for a person without a click, and never calls a 1.x-only method.
- File-write audit over every scenario (the IDE writes no project file outside the allowed set; the new engine folders `packets/`, `before-apply/`, `verdicts/`, `apply.journal` are engine-written only).
- Look for IDE analogues of the engine findings: a read that mutates IDE state destructively; a stale-hash dead end in the IDE's own state machine; lost unsaved buffers on engine restart (P-B for the IDE); numeric ID parsing; unbounded client-side event queues.
- Check the performance budget (IDE plan §8.1) and the accessibility pass again with the new screens on macOS.
- Write findings as `IA-nn` in `docs/ide/reports/self-audit.md`, fix what is IDE-side, file engine gaps in `docs/ide/followups.md`.

#### I-5 Final report and stop
`docs/ide/reports/followup.md`: the queue fully drained (or each remaining entry waived by the owner), the I-3 checklist, the self-audit, the IDE plan's "Done" criteria re-checked for macOS. Stop.

---

## 7. Testing and CI

- Engine: `npm run typecheck && npm test` and the CI commands of `CLAUDE.md` stay green after every commit; the audit tests (`test/audit/`, after S0-02) and the kill-mid-step tests (S1-00) run in CI; new tests per item as listed. No test calls a real model or needs a real key.
- Benchmarks (S0-07, S0-08, S6-x) run on synthetic projects built by a script with no model (copies of the sample's feature as drafts, or frozen copies with valid hashes); assert bounded `Workspace.load` counts and generous wall-time bounds, not exact timings.
- A read-purity test (S1-03) covers every `reads: true` method in `rpc.ts` with fixture params.
- A "one approval per flow" test (S2-01) covers every flow entry.
- Platforms (OD-13): macOS job is the reference and blocking; the existing Ubuntu job stays as a portability signal; no Windows job (DF-2).
- IDE (Stream I): the IDE plan's §10 on macOS, plus the new call-log and capability tests; the live suite against the final engine with `SHERPA_RECORDING` and `--now`.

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

---

## 9. Decisions of the owner (answered 2026-12-14)

All 19 decisions were answered by the owner on 2026-12-14, together with seven principles (P-A…P-G, §2.1). The first decision file you write records them (§0.2-7). Each entry keeps the question in one line, the options that were on the table, the answer, and what it does to this plan. Where an answer created a tension, the "Note" line says what to watch.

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
- **Plan effect:** wave S2 rewritten (S2-01…S2-08); acknowledgement, sub-signature and cap items dropped; protocol 2.0.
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
- **Plan effect:** S0-14, §5.8 (DF-1, DF-2), I-1.

### OD-14 ID scheme
- **Owner answer (2026-12-14):** new change and decision records get collision-free ULID-based short IDs (e.g. `CH-01JF8Q`); old IDs stay valid; the UI always shows the title beside the ID.
- **Plan effect:** S6-08, I-3 item 10.

### OD-15 `close` and `park`
- **Owner answer (2026-12-14):** `close` reverts the draft; `park` becomes a real `parked` state that keeps the draft reserved, is resumable, and warns when another flow touches that IR. Plus P-G: cross-platform resolution before any exception.
- **Plan effect:** S1-14, S2-07.

### OD-16 IDE use before Stream I
- **Owner answer (2026-12-14):** the team does not use the IDE before Stream I is done; no interim patch; Stream I starts right after Stream S closes.
- **Plan effect:** §6.1, §2.2 (queue only during Stream S).

### OD-17 Merge cadence
- **Owner answer (2026-12-14):** one merge at the end: the owner merges `sherpa/followup` into `develop` once, after Stream S; the session never merges or pushes. Stream I's branch is cut after that merge (preferred), or from `sherpa/followup` if the owner asks to start earlier.
- **Plan effect:** §0.3, S6 exit.

### OD-18 The criterion and the policy
- **Owner answer (2026-12-14):** P-E: the policy never approves; it becomes the measurable high-confidence criterion that decides when sherpa proposes the green light, evaluated by a model-agnostic, unbiased evaluator (a model that did not write or refine the spec, clean context, no iteration history; sees only brief, IRs and the programs' evidence; where possible a different tier or provider). Criterion: LCB95 ≥ 0.85 on ≥ 120 defects plus a false-block bound on ≥ 30 independent sound files; until met, propose the green light conservatively.
- **Plan effect:** S2-06, S4-11, E10, S5-06.

### OD-19 Smaller choices
- **Owner answer (2026-12-14):** all defaults accepted: env vars override project settings only with an explicit `--allow-env` flag; high-risk review stays G2-only until E7 shows value; project profiles included in G0's fingerprint; packs bumped to 0.4.0 together with the next sample freeze; `sherpa gc` with defaults (cache 30 days / 2 GB, run logs 90 days; never touches committed records; the IDE may suggest it over a threshold); a per-project allowlist of public e-mail addresses for redaction.
- **Plan effect:** S0-10, S4-07, S0-19, S5-08, S6-04, S6-09.

---

### Clarifications T1–T8 (answered 2026-12-14)
After the 19 decisions, eight points where they interact were put to the owner. Answers are in the summary table at the top (rows T1–T8). In short: one green light per attempt and G5 kept separate (T1); hand code to rewrite becomes a question back to iteration (T2); `Q-1` answered with the default "No, archived notes are not shown anywhere." (T3); the session never gives the real sample's green light, G0 accepts on copies only, old unsigned approvals not counted, L4 port-owner sign-off removed (T4); protocol 2.0.0 (T5); a standing go-ahead for real-model runs, measurement/improvement experiments on copies only, recorded as a decision (T6); evaluator = another Claude tier in a clean context, external provider deferred to E10 (T7); suite logistics and external generation of new cases (T8, S5-01).

## 10. Done

The follow-up is done when: every Stream S item is done or waived by the owner in writing (deferred items of §5.8 excepted); the 11 audit tests (two rewritten for P-C) are `it` and green; every long step has a passing kill-mid-step test; every flow entry reaches `done` with exactly one recorded human approval; `npm test` and the CI commands are green on macOS (and the Ubuntu job); `docs/protocol.md`, `docs/ir-reference.md`, `docs/ide-guide.md` and `docs/sherpa.md` match the code; every IDE-visible engine change has a queue entry and every entry is drained or waived; the IDE's I-3 checklist and self-audit are complete on macOS; each experiment that ran has its pre-registration and report; nothing was pushed or merged by the session.

---

## 11. Order and model use at a glance

| Step | Waits for | Model use (subscription, notional $) |
|---|---|---|
| §0 reply | — | none |
| S0 (S0-15 first) | §0 reply | none |
| S1 | S0 | none |
| S2 | S1 report + owner go-ahead | none |
| S3 | S2 report + owner go-ahead; suite access (OD-2) | ≈ $26 (E1 + G0) |
| S4 | S3 | ≈ $80–170 (E3–E8, E10) + G0 accepts |
| S5 | S4 | ≈ $20–30 writing + E9 $35–130 + S5-07 cost runs |
| S6 | S5 | none |
| Owner merges `sherpa/followup` | S6 report | — |
| Stream I | the merge + owner go-ahead | none |

If the subscription limit is reached at any point: stop, report, wait (OD-1).

---

## 12. IDE re-alignment queue

Append entries here (format in §2.2) at the end of each Stream S work item whose IDE impact check says "yes". Stream I drains them in order and marks each `done in <commit>` or `waived by owner (<date>)`. The rows below are **pre-registered by this plan**; confirm or edit each when you implement its item, and add any you find. Protocol 2.0 (§2.1-15) means the IDE supports 2.x only after Stream I.

| RQ | Engine item | IDE change (crate / screen) | Capability | Acceptance (IDE test) |
|---|---|---|---|---|
| RQ-01 | S0-01, §2.1-15 | parse `capabilities.fixes`; assert required flags at connection; bindings for protocol 2.x (`sherpa-client`, `sherpa-protocol`) | — | hello tests with `FakeEngine` variants; binding test |
| RQ-02 | S0-04 | show `advisoryWhy`/`merged` on questions from judges | — | view-model test per reason |
| RQ-03 | S0-07, S0-08 | relax refresh debounce and busy heuristics | `reads-linear`, `reads-off-loop` | live test: read answered during a long write |
| RQ-04 | S0-09 | show `recorded` vs counting approvals | — | tree view-model test |
| RQ-05 | S0-14, OD-13 | IDE CI and docs macOS-only; three-platform requirements deferred | — | IDE CI on macOS |
| RQ-06 | S0-15 | harness passes `--now`; copies prepared with `Q-1` handled | — | live suite with clock after 2026-12-24 |
| RQ-07 | S0-16 | refresh snapshot (`policy.show` is a read) | — | binding test |
| RQ-08 | S1-00 | Resume after engine crash/restart in every phase | `resumable` | kill-the-engine live test |
| RQ-09 | S1-01 | remove roles everywhere (`waiting.who`, approvers view, pre-check) | `no-roles` | call-log and view tests |
| RQ-10 | S1-02, S2-05 | no "partially applied"; failures after the green light as questions | `transactional-apply` | FakeEngine failure test |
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
| RQ-24 | S2-01 | flow driver for iteration + one green light; remove brief/Behavior/Result approve drawers; migrate old records' display | `green-light` | headless flow tests for every entry; call-log: one approval |
| RQ-25 | S2-02, S2-03, S4-07 | judge questions in the inbox, grouped by subject, with evidence and proposed answer | — | inbox grouping test |
| RQ-26 | S2-04, S2-06, S4-11 | green-light drawer (clarified items with provenance, evaluator verdict, "why not yet") | — | drawer view-model test |
| RQ-27 | S2-07 | cross-platform proposal card | — | question card test |
| RQ-28 | S3-05, S4-08 | verdict provenance (replayed / sampled k/n / flaky) | — | gate popover test |
| RQ-29 | S4-01…S4-05 | new question/diagnostic kinds (blind-scenario step diff; brief ⇄ behaviour card) | — | findings view tests |
| RQ-30 | S4-09, S5-08 | refresh Markdown and sample fixtures | — | fixture replay |
| RQ-31 | S4-12 | provenance shows the model and tier each gate used | — | provenance view test |
| RQ-32 | S5-04, S5-05 | bind `trace.matrix`; drop "from this machine's logs" label | — | binding test |
| RQ-33 | S6-02 | cost preview from `flow.plan`/`gate.plan` | — | confirm-threshold test |
| RQ-34 | S6-04 | suggest `gc` over a threshold (`gc.plan`) | — | settings view test |
| RQ-35 | S6-05 | `flow` event; `seq` + `rpc.since`; drop own `generated/` watcher where capable | `flow-event`, `events-seq`, `watch-generated` | reconnect test; call-log: no post-event status reads |
| RQ-36 | S6-07 | per-file `ir.check` | — | IR edit test |
| RQ-37 | S6-08 | non-numeric IDs; titles beside IDs | — | tree and parser tests |
| RQ-38 | S6-09, S6-10 | `leaks` locations; each drained `F-nn` | — | per entry |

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
