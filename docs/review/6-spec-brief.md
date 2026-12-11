# sherpa: brief for the bilateral pass

2026-12-11 · replaces `studio-motore/spec-addendum.md`. It follows the revised plan in `3-piano-rivisto.md`; the open decisions it depends on are in `4-decisioni.md`.

## Start here

You work in the sherpa repository, on `develop`, after the closing pass (commit ac3faae and the branch that records the owner's answers to it). Read before you change anything: `README.md`, `docs/m4/report.md`, `docs/m5/report.md`, `docs/m5/answers.md`, `docs/decisions/0001` to `0044`, and this brief. The original brief still holds wherever this one does not change it; where the two differ, this one wins.

Study first. Write a short report: where each part of this brief touches the code (files and functions), what in it conflicts with a recorded decision, and your questions. Bring it to me before you write code.

One answer of mine is a precondition of M6: whether a person may approve the readable rendering of scenarios (question 1 in `4-decisioni.md`). This brief assumes yes. If I say no, stop and ask for the amended brief.

## Role and mission

The first pass made the IR absolute: generated code is never edited, and a hand edit is drift that the hook and G4 refuse (0020, 0030). It also left three things that the goal does not allow. A person freezes every IR by approving a diff that lists element keys and nothing else. The findings of G2 were answered by editing the IR from outside the engine. And nothing tells a hand-edited draft from one the engine wrote.

This pass makes sherpa spec-driven on one side and code-driven on the other, under two constraints on the IR:

- **Only AI modifies and evaluates the IR.** No person writes or corrects IR text. People state intent, approve behavior, answer questions and decide escalations.
- **The IR holds no platform code.**

The pass succeeds when both statements below are true and the gates still prove what they proved before.

Spec-driven. A developer brings a specification in prose. A top-tier or balanced model interviews them to a brief. The IR is written from the brief. A cheap model generates the code of each platform, deterministically in the sense defined below, and the code is validated by programs before any model or person judges it.

Code-driven. A developer who knows one platform edits its generated code inside a Change. An agent studies the edit and clarifies the intent with them, in rounds. The agent updates the IR, and the other platforms regenerate from it. The hand-written code either is absorbed, or survives as a declared and bounded exception.

## The method, amended

**Who writes the IR.** Only engine operations: `ir write`, `ir revise`, `ir rename`, and program operations (bump, asset hashes, links). Every draft is the result of recorded operations that a program can apply again to get the same bytes.

**Who evaluates the IR.** Programs first (schema, linker, CEL types, the interpreter, mutants, provenance), then models under the evidence rule (0012, 0037, 0038), each measured by G0. A person never approves IR text. A person approves a **behavior packet**, which a program renders: the intent in a sentence; new and changed scenarios as given/when/then with the computed outcome; the behavioral diff as before/after sentences at the grain of a transition, a node or a step; assumptions and downgraded facts; open questions with options and a default; the risk, the ladder and surviving mutants in words. Scenarios are part of the IR and only a model writes them; the person approves what they say, bound to their hash, and asks for a change in words.

**Who freezes.** A policy record written by the engine, when every condition below holds and a program has checked each; otherwise an **exception packet** goes to a person. A major version, a high-risk file and an L4 port always go to a person, on an exception packet in prose.

**Two decisions per Change.** *Behavior*, before the patch: the intent and the scenarios. *Result*, after it: the freeze verdict or audit, the regenerations, G3 per target, what happens to the hand code. Nothing else asks for a signature on the normal path.

**Hand code.** It is the last rung of a ladder of four, never the default: no behavior change (a token, or a signed platform-only choice); backport; adoption of the expert's bytes as a seed; a unit people own, with a reason, an owner, automatic renewal and a cap.

**Platform layer.** No free partial classes. A capability one platform has is an optional port with a generated default. Visual finish that changes no observation is a neutral hook, declared in the IR by name and attachment point, with its body in `native/<target>/hooks/`.

## Definitions

**Deterministic** means three properties, each with its own proof.

| Level | Property | Proof |
|---|---|---|
| D1 replay | The same committed inputs give the same bytes with no model call | A CI job on a clean clone, with a provider that refuses every call: zero calls, zero writes, no drift |
| D2 behavior | Every accepted cold regeneration gives the same observations on the scenario vectors and on seeded random walks | Random walks from the interpreter; 3 units × 5 cold regenerations, at least 12 of 15 green at the first check and 15 of 15 after repair |
| D3 process | Everything that influences the output is in the unit key, the G0 fingerprint or the lock's provenance; what does not change the code does not change its hash | Changing `effort` or the provider changes the fingerprint; a version bump or a new pack guide with the same slice and stub leaves the code hash and the G3 approvals intact |

Determinism never rests on sampling parameters. D2 holds on the observations the IR defines; what they do not see (layout, timing) is covered only by view tests, from M14.

**Random walk.** A synthetic scenario: a start, a sequence of events, port answers drawn from the outcomes the contract declares. The interpreter runs it as it runs a written scenario and computes its records. Its seed derives from the IR hash. At the freeze of a feature write the walks' records to `walks.json` beside the vectors, with the version of the interpreter and of the generator that made them; it is derived data, outside the hash a person approves, read afterwards and never recomputed, so a change to the interpreter does not change approved files. `sherpa walks write` redoes them as an explicit event that reopens G3. A stored oracle must be checked: both files carry one oracle version in their header (the semantic version of the interpreter, which for walks covers the generator and the seed algorithm). On entering G3 and G4, when that version is the engine's, recompute both files from the frozen IR and fail with `oracle/edited` when the bytes differ; when it is not, change nothing, fail with `oracle/version` and ask for `sherpa vectors write` or `sherpa walks write`, which rewrite the files and reopen G3. For the feature's scenario tests only, add the walks' IDs to the list of scenarios the engine passes to the test template, which makes one test per scenario, and their records to the feature's vectors unit: a change in the engine, not in a pack. The end-to-end tests of the composition keep the written scenarios only. G3 layer 1 checks, as it does for scenarios, that every walk in `walks.json` has a test and that the test ran (`trace/walk`); the trace report shows the walks as one line.

**Faithful** (experiment E1). A hand change is faithfully backported when, within the limits of a Change (two revise attempts a round, three rounds, four revise calls) and the soft cost cap: the expert's held-out expectations pass on the patched IR in the interpreter; the hand code passes the full vectors of the patched IR, walks included, with no divergence left open; and the other target, regenerated cold, passes the vectors, the walks and the held-out expectations.

## Decisions already made

These are fixed for this pass. If one blocks you, stop and explain why with evidence.

| Topic | Decision |
|---|---|
| Unit of work | One Change object with a Spec mode and a Code mode, in one worktree and branch |
| IR patch from code | Path B: the patch is a draft that is never frozen before the checks pass; full vectors; then the three checks. No observe mode. No pack change before M14 |
| Step history | A neutral contract: `history` also returns `availableFrom`. No variance on contracts |
| Equivalent mutants | A marked mutant leaves the score. A model proposes the mark with a reason; a program searches the walks for a counterexample; the person sees one sentence in the behavior packet |
| Equivalence | Semantic: cold regeneration, vectors, walks, contract tests, parity. Never zero diff |
| Verify | The AI static check an author asks for is advisory. It blocks only with evidence a program can check again |
| IDE | The future IDE is a client of `sherpa serve` and nothing else (0033) |
| From the closing pass | Conventions file; decision log entries tagged spec or code; the four iOS store findings; pinned Gradle downloaded by the engine; the step-counter pilot; the package name stays a placeholder |

Reopened by the review, pending my answer (`4-decisioni.md`): what a person signs at freeze (D-1), when the policy may attest (D-2), the approver's identity (D-7), how the intent is clarified (D-8), the fate of hand code (D-5), the platform layer (D-6). This brief follows the recommendations.

## Design

The engine's internal design is yours within this section. Record each choice in `docs/decisions/` from 0045 on.

**Provenance (R2).** A committed register holds, for each draft: the hash it started from, the operations (the patches as the role returned them, or the name and arguments of a program operation), the role, the model, the hash it ended at. G2 layer 1 fails with `ir/hand-edited` when the draft's hash is not the end of a chain. A CI job applies the recorded operations again and must get the same bytes. State the limit in the decision: an agent with access to the disk can forge coherent operations; the register makes every change reproducible and stops shortcuts, it is not a cryptographic proof of authorship.

**The reviser and the author loop (R3).** A new pinned role, `irReviser`. It answers with operations addressed by element (`{file, op, at, yaml}`); a program applies them and refuses any on a frozen file, on a locked scenario or outside the Change. Its inputs: the draft, the snapshots, the conventions, the log entries in force, the open findings. Never code. For each finding it has three exits: a patch; `reject` with evidence a program checks; `needs-intent`, a question to a person with options and a default, allowed from the first round. `ir write` writes one file at a time in freeze order and, from its second attempt, repairs through the reviser's operations.

**Scenario writer (R4).** A new pinned role. Its context is built from an allowlist: the intent (the brief, or the confirmed intent of a Change), the vocabulary of the IR (IDs, types, events, states), the existing scenarios, the conventions, the semantics page and the scenario schema. It never holds transitions or guards, a path under `generated/`, `native/` or the copies of units people own, or the diff reader's output; the engine refuses the call before it is made. It writes the scenarios of both pipelines, from M7. Locked scenarios carry a hash, and G2 layer 1 fails when a patch changes one.

**Policy (R5).** The record has the form of an approval (0015) with `by: policy@<version>`. Only `freeze` writes it; `approve --by policy@…` is refused. It attests only when all of these hold:

| # | Condition |
|---|---|
| P1 | Today's deterministic layer, plus provenance |
| P2 | The version's scenarios come from the scenario writer, a person approved them in a signed behavior packet, and they are locked |
| P3 | The mutation score is over its threshold, and every changed element has all its mutants killed by approved scenarios |
| P4 | Coverage both ways between brief and IR, with no uncovered requirement and no untraceable element; no new assumption; no downgraded fact |
| P5 | No open blocking finding of the verifier or the probe. The probe reads two different views (the YAML and the Markdown projection) with the implementer's model |
| P6 | Not a major version; not high risk; not L4; no new variance; no lowered risk level |
| P7 | Every judge role involved has a G0 case with recall over its threshold, and its G0 group is unchanged since the baseline. An unmeasured role neither attests nor blocks |
| P8 | Attempts and budget not exhausted |

**Earned autonomy (R6).** Two classes can be activated: patch, and minor that is not high risk. Until a class is active, the Result decision includes an audit packet, shown before the policy's verdict. Beside the real audits the person gets calibration packets in the same form, which belong to no Change: a program renders them from copies of the project's IR files, half sound, half with a defect seeded by an agent that did not build the packet. The person knows calibration exists, not which packets are defective. The answer is a `calibration` record, never an approval, and counts in human minutes only. A class activates on: 30 shadow freezes of that class; no case where the policy attests and the person refuses for a real defect; at most one override; the judge chain over its threshold on the seeded suite; of 15 defective and 15 sound calibration packets, at least 12 defects recognised and at most 3 sound ones flagged. After activation, one freeze in ten is still audited, and one real defect found on an attested freeze deactivates the class and becomes a G0 case. Say in the decision what these numbers do not prove.

**Approvals (R7).** `gate packet` shows the packet and returns its hash; `gate approve --packet <hash>` is refused on another hash. The record is signed with the person's SSH key (`ssh-keygen -Y sign`) and accepted only when the key is in `.sherpa/approvers.yaml`, which lists people, keys and roles: `owner`, `port-owner:<port>`, `platform-expert:<target>`. Behavior and Result of a Change: an owner or the platform expert of the edited target. The exception packet of an L4 port: its port owner. Major and high risk: an owner. A change to the approvers file counts only in a commit an owner signed. State the limit: a key with no passphrase or hardware confirmation can be used by an agent on the same machine.

**Packet language (R1).** Sentences use the texts of the catalog and element names rendered as words. IR identifiers appear only in a closing "References" section. A lint, `packet/language`, refuses in the body: YAML syntax, CEL expressions, dotted paths, IR identifiers.

**Questions (R9).** The open questions of a brief already have an owner, a default and `closesAt`, which is a gate and not a time. Keep the owner and the default and add: a `due` date, whose default is `limits.questionDays` working days; `inbox list`, which shows what waits for a person; `inbox notify`, which runs a command when an entry is born and when it is due, and reads that command only from the user's settings outside the repository, never from a file in it; delegation of a due entry to every owner; and `limits.changeWaitDays`, after which a Change with no answer is `parked`, off the active queue, until a command reopens it. While an entry is open the Change is `waiting` and commands exit with 3. A due question on a file outside P6's classes turns its default into an assumption, which by P4 reaches a person in an exception packet. On a major, high-risk or L4 file no default is applied.

**Clarifying the intent of a code change.** A new pinned role, `diffReader`, in an isolated context: it sees the diff, the touched code and the IR, and produces only questions, up to five, in the vocabulary of behavior, with options and a default. It writes no intent. Its output enters no other context. The person answers and writes the intent in their own words; a program refuses an intent that repeats eight or more consecutive words of the reader. That check stops a copy, not a paraphrase: how much of the code still reaches the intent through the questions is what E1 measures. The scenario writer sees the person's intent and the vocabulary. The person signs Behavior. The reviser writes the draft patch. The engine runs the three checks and the differential: the walks of the draft, run on the hand code. A program groups the divergences by cause (same state, same event, same first observation that differs) and renders each group as one question with three answers: the code is right (the intent grows, back to the scenarios), the intent is right (the expert fixes the code), this platform only (a hook or a variance). The loop ends with no divergence open, or after three rounds or eight questions with an exception packet. A Change makes at most four `scenario propose` calls and four `ir revise` calls.

**The three checks on a draft patch.** C1 in the interpreter: the new scenarios on the last frozen IR must fail or not run; otherwise `scenario/not-discriminating`, unless the Change ends with no behavior change. C1 native, only when no vocabulary is added: the same on the code at the Change's base commit; a confirmation, not a gate. C2: the new scenarios on the hand code, with the draft's vectors, must hold; otherwise code and intent disagree and nothing is forced. C3: the existing scenarios on the hand code must still hold.

**Revalidate, do not regenerate (D3).** The content hash in the lock, the state of a file and the code hash of G3 are computed on the body without its header line. The unit key keeps its value and still indexes the cache; the plan and the lock also record its two halves, `inputs` (slice, stub, path, wire) and `process` (the implementer key and the pack version). The lock tells `input`, the key a file was generated under, from `validatedUnder`, the key its checks last passed under. A unit whose `process` changed while its `inputs` did not is `revalidate`: the engine runs build, tests, static problems and the G3 verifier on the changed checklist entries over the existing bytes (the whole checklist when more than 30% of the entries changed, or the part of the guide before them); on a pass it updates `validatedUnder`, copies the cache entry under the new key and calls no implementer; on a failure the unit is `stale` and is regenerated as today. `sherpa lock migrate` rewrites existing locks. `generate --cold` skips the unit cache and the call cache and writes nothing into the tree. Build all of this in M6a, so the experiments run on the engine that stays. `effort`, the provider and the prompt hash go into the G0 fingerprint and the lock's provenance, not the unit key. G0 blocks by group. The engine fails a call whose returned model ID differs from the pinned one; find out in M6a whether the `claude-code` provider returns it, and say so if it does not. When fewer than 90% of the judge chain's verdicts agree across three readings of the seeded suite and of twenty sound IR files, the policy attests only on two readings that agree; two readings that disagree attest nothing and produce an exception packet.

**Changing a model.** G0 on the role's cases; baseline accepted by an owner; for the implementer, units become `revalidate`, then the cold proof; for a judge role, the seeded suite again and P7's thresholds; then one attempt to re-adopt the units people own for `model-capability`.

**The ladder for a hand edit.** The engine tries the rungs in order and records each outcome in the Change.

1. No behavior change. A token: the edit is a value of an L2 token, goes through the IR, and the other platform follows. Platform only: the person says so in the Result decision and the Change records it with a reason; the code goes to a neutral hook, or before M14 to rung 4 with reason `neutral`.
2. Backport, as above.
3. Seed. The expert's bytes enter the lock with `origin: person` and stay as they are while they pass static checks, full vectors and walks of the new IR. The cold regeneration runs outside the tree as proof that the IR suffices, and is discarded. The seed is never an input of the writer, the reviser or the scenario writer; the implementer gets it only as the previous file of minimal-diff mode. When seed and IR diverge on a vector or a walk the IR wins and the file is stale. For these units a changed region whose element did not change blocks.
4. A unit people own. A mandatory reason: `ir-gap` (never approvable, back to rung 2), `pack-gap`, `model-capability`, `platform-quirk`, `neutral`. An owner. A committed copy under `.sherpa/units/`. Automatic renewal when the contract changes and the code still compiles and passes static checks, the new vectors and the walks. Escalation only when it fails: keep (refused if the code fails the new contract), accept, adapt, with a recommended default. A cap per feature, default 2, over which G4 asks for a decision.

**Hooks.** A hook with a contract is an existing port with `optional: true`: the pack generates a default that satisfies the contract, and the platform that implements it puts a module under `native/<target>/`. A neutral hook is the one new element kind: a name, an attachment point and a ladder reason, no contract. Attachment points are a closed, neutral vocabulary in the IR schema (a view node by ID; appear, disappear, foreground, background), which the pack translates; its body is under `native/<target>/hooks/`, its default is empty; vectors, walks and view tests must give identical observations with the body and with the default; imports are allowlisted and the state holder is out of reach. `l0/platform-name` applies to hook declarations. Platform permissions stay in the host apps (0041) until marks are lowered.

**Conventions.** `.sherpa/conventions.yaml`, atomic entries with IDs. Each entry comes from a person's signed answer to a question and names it. The file's hash is an input of the writer, the reviser and the scenario writer, and is in the provenance register. A change marks the IR files written under the previous version, and at their next version the judges of G2 read the whole file again. The implementer and the probe never read it.

**Roles and budgets.** Add to the configuration schema: `irReviser`, `scenarioWriter`, `diffReader`, and `budgets.change` with a soft and a hard cap, each for ordinary and high-risk Changes. At the soft cap the engine stops and asks the person whether to go on; over the hard cap the status is `needs-human`. Every command of a Change or an experiment passes `--run <id>`. A new role or prompt enters with its G0 case, labelled by a program, in the same milestone. When a judge misses its threshold, measure the same case at a higher effort and then at the next tier, and choose the cheapest that passes.

**Costs.** Log `durationMs` on `gate` and `generate` events and the lead time from `needs-human` to approval. The engine counts a Change's human decisions from the signed records and its other interactions (answers to questions and divergences) from the log; the normal path has at most two decisions and eight interactions. Before the repair loop, a deterministic triage: when no file the compiler names is a writable unit, the status is `needs-human` and no attempt is spent.

## Failure modes and required behavior

Each failure below has one required behavior. Implement it as written and add a negative test that proves it. If a behavior proves impossible, stop and tell me rather than weakening it.

| Failure | Detected by | Required behavior |
|---|---|---|
| A draft edited by hand | Provenance | `ir/hand-edited`, G2 layer 1 fails |
| A draft edited by hand, register edited to match | Provenance replay | The CI job fails |
| An approval with no signature, an unlisted key, or a role not allowed for the gate | Approvals | Refused |
| An approval of a packet other than the one shown | Packet hash | Refused |
| `approve --by policy@…` | Approvals | Refused |
| A packet with YAML, CEL or an IR identifier in its body | `packet/language` | Refused |
| One of P1 to P8 does not hold | Policy | No attestation; an exception packet |
| A role with no G0 case raises a blocking finding or counts for P7 | G0 | Refused; the role is `unmeasured` |
| The scenario writer would see code, transitions or the diff reader's output | Context allowlist | The call is refused before it is made |
| A proposed scenario does not tell the old IR from the new | C1 | Refused; proposed again, unless the Change ends with no behavior change |
| Hand code fails the intent's scenarios | C2 | Nothing forced. No IR patch |
| Hand code does something the draft does not say | Differential | A question to the person; no freeze while it is open |
| A patch changes a locked scenario | G2 layer 1 | Fails |
| A question is due on a major, high-risk or L4 file | Inbox | No default applied; the Change waits, then is parked |
| A notification command written in a file of the repository | Inbox | Ignored |
| An intent that repeats a sentence of the diff reader | Intent check | Refused |
| Only the header of a generated file changed | State of the file | Not `edited` |
| The approvers file changed in a commit no owner signed | Approvals | Approvals by the added keys are refused |
| The returned model ID differs from the pinned one | Runner | The call fails |
| A pack guide changes and an existing file no longer passes | Revalidation | The unit is stale; `validatedUnder` is not updated |
| Generated code edited outside a Change | Hook, CI drift, G3, G4 | Blocked, as today |
| A template, data or test unit edited by hand | Drift | Never approvable. The change goes through the IR |
| A seed diverges from the IR on a vector or a walk | Tests | Stale, never current |
| A unit people own changed after its approval, or fails its new contract | Hashes, tests | Drift; G3, G4 and the hook fail; escalation, exit 3 |
| A unit people own with reason `ir-gap` | Unit record | Refused |
| A hook body with no declaration in the IR | G3 | Fails |
| A neutral hook changes an observation | Vectors, walks, view tests | Refused |
| A record of `vectors.json` or `walks.json` edited by hand | G3 and G4 entry | `oracle/edited`, fails |
| The engine's oracle version changed and the files did not | G3 and G4 entry | `oracle/version`, not `oracle/edited`; the rewrite command restores it |
| A walk in `walks.json` has no test, or its test did not run | G3 layer 1 | `trace/walk`, fails |
| Two readings of the judge chain disagree | Policy | No attestation; an exception packet |
| A platform name in a hook declaration | `l0/platform-name` | Fails |
| A platform-only outcome with no signature | Change | Refused |

## Experiments

**E0, the first real freeze.** In a copy, the four IR files of the notes sample from the real writer to freeze, with the reviser answering every finding, scenarios from the scenario writer, behavior packets I sign, and no hand on the IR. Stop when a file still has blocking probe findings after two full author and reviewer cycles, when more than half of the findings become `needs-intent`, or over $25: the fault is then in the probe, the semantics page or the conventions.

**E1, fidelity of the backport.** Ten hand changes written by a platform expert, each with two or three held-out expectations in prose and the minutes a manual port to the other platform would take. Five with a careful intent, five with a one-line intent; on the second five, two arms on the same change: questions without the diff, and the diff reader. Six negative controls, counted apart: an intent that contradicts the code; three bugs in the hand code (a wrong edge case, an extra effect, a forgotten state); a refactor with no behavior change; behavior of one platform. Report the bugs adopted, counted by program: for each bug the expert first writes the wrong behavior as an expectation, the scenario writer transcribes it in a fresh context, and the bug is adopted when that scenario passes on the frozen IR. It must be none. The expert writes the bugs; another person, who does not know which changes carry one, answers the questions. Three cases are a minimum control (say what they cannot prove) and are repeated on the pilot with three other bugs. When more than 30% of the held-out expectations cannot be transcribed, say that the oracle is weak and do not call a go. One negative control accepted in silence stops the experiment.

The rule, stated before the run. Of ten: four or fewer faithful, no-go; nine or more, go; otherwise ten more. Of twenty: fifteen or more, go; eleven or fewer, no-go; twelve to fourteen, I decide on the table by class. The verdict of a change is that of its first run. Apart from the rule, for every change, repeat the part with no person in it (revise and cold regeneration, scenarios already approved) twice more and report how many changes keep their verdict in all three runs; under 70%, say that the verdict of E1 is unstable. Assign each failure a cause by program, from the step that stopped (judge, scenario writer, reviser, code, implementer or pack); a change stopped by a judge's finding that was then rejected with evidence runs once more, and false findings are counted apart. Three of the ten manual ports are done for real and timed. Go also needs the median human minutes of a Change, decisions and interactions, at or below half the median minutes of the manual port. Stop on a median over $2.50 a change, over eight decisions or ten human minutes, over half the changes outside the vocabulary, or over 30% of backports that add a variance or a platform name. Report the table per change, the classification (behavior, token, neutral, platform capability, outside the vocabulary) and what the rule can and cannot tell apart.

Three exits: go; a restricted go for the classes that hold; no-go, where the code-driven pipeline shrinks to hooks, L4 and units people own, with no backport.

E1 runs again on the pilot with the prompts of the diff reader, the scenario writer and the reviser unchanged since the first go/no-go. If they changed, say so, and the second run counts as tuning.

## Milestones

Work in thin slices, riskiest hypothesis first. At each stop, report and wait for my approval. Each stop report covers what exists, how you verified it (commands and results), deviations, what was not verified, open questions, and cost in three numbers: dollars at API prices from the run logs, machine minutes, human decisions and minutes. Each milestone has a cap of human hours; passing it is a stop.

Across all milestones, stop on: a negative control accepted in silence; a freeze reached with an edit of the IR outside the engine; a cost per Change over its cap three Changes in a row.

**M6a, the AI-only rules and the lock.** The reviser with its G0 case; provenance and its replay; signed approvals and the approvers file, with two test people in the sample; `gate packet` apart from `gate approve`; the body hash, `inputs` and `process`, `validatedUnder`, the revalidation states, the lock migration, `generate --cold`; the configuration schema for the new roles and budgets; the model ID check. Accept when the replay passes, the sample's locks migrate, a version bump and a new guide leave the code hash intact, and a cold generation calls the model with a full cache. Stop.

**M6b, the review surface and the walks.** The behavior packet, the exception packet and the lint; conventions; the two sides of the log; questions with due dates, delegation and parking, the inbox and its notification; the random-walk generator, its IDs in the template scope, its records in the vectors, and its self-test on the mutants; durations, the count of decisions and interactions, triage, a timeout per role. Accept when: the packets of the sample's existing versions pass the lint; I recognise at least four of five seeded defects among ten packets and flag at most one of the five sound ones (a minimum gate: say what five cases cannot prove); the walks run on both targets with no change to the text of a template, to a pack version or to the key of a model unit, and the tests take at most twice as long. Stop when the templates cannot take the walks' IDs unchanged or fewer than ten walks fit, and bring me the choice. I approve the sample's G3 again once, here.

**M7, experiment E0.** The scenario writer with its G0 case on two models; `ir write` per file; the policy's verdict computed and recorded in shadow; E0. Accept when: four files are frozen and replayed; every blocking finding is closed by a patch, a rejection with evidence or an answer; the cost and duration of each kind of call are measured, the same reviser call is measured with the `anthropic` provider and prompt caching, and the estimates of the later milestones are computed again. One negative test for each of P1 to P8.

**M8, experiment E1 on the notes sample.** The diff reader with its G0 case; the clarification loop; the three checks on the draft; the script and the table. Stop with the figures and the first go/no-go.

**M9, determinism and measured judges.** The replay job; the fingerprint; G0 by group; the canary; the cold proof on three units, one per kind, each the one with most repair attempts in the run logs or, with no history, the longest slice; the judge chain read three times on the seeded suite and on twenty sound IR files (the four frozen files of notes and sixteen equivalent variants made by program; it may block at most two, and a block is false only when the finding is refuted by program or by the expert; state the power of that threshold and repeat the measure on the pilot's files in M10); the policy's verdict for G3 recorded in shadow; a suite of 40 seeded IR defects that pass the deterministic layer, written by an agent that built neither the judges nor their prompts, with 10 from me and 15 held out from all tuning; G0 cases for the G3 verifier, the high-risk reviewer (a defect across two files), the IR writer and the escalation implementer; mutants on `visibleWhen`, `enabledWhen` and the remaining use-case steps. Accept when: replay gives zero calls and zero diffs; the cold proof holds; the judge chain finds at least 36 of 40, the one criterion that decides. Report beside it the recall on the 15 held out and on the 25 used for tuning: when the held-out recall is more than 15 points lower, tune again and write 15 new cases. Report what the threshold separates and what it does not.

**M10, the step counter through the spec-driven pipeline.** `examples/steps` as in my answers: the L4 high-risk port `StepSensor`, a neutral contract with `availableFrom`, host apps, permissions in the host apps; the interview with options, defaults and a read-back; the iOS store fixes; the pinned Gradle. Accept on frozen files with no hand on the IR, the port's exception packet signed by its owner, G3 with the high-risk review, G4 on both targets, a yes/no checklist run on a physical iPhone and a physical Android phone, the readability test of M6b repeated on the pilot's packets, and the measured cost of the whole pipeline beside the estimate. Name what you lack.

**M11, experiment E1 on the step counter.** With unchanged prompts. Stop with the second go/no-go.

**M12, hand code.** The ladder, the seed, units people own, renewal, escalation, the cap, the drift states, the hook and CI. One test case per rung.

**M13, the Change.** Storage, lifecycle, worktree, the two decisions, the clarification loop as a product, the token and platform-only outcomes, Verify, cancellation and progress, the budget per Change. One documented script takes a code-driven Change on the sample from a hand edit to G4 on both targets with at most two signed decisions.

**M14, platform hooks and view tests.** View tests from templates on the accessibility tree in both packs; a new version of the IR schema with `optional` on ports, the neutral hook kind and the vocabulary of attachment points, all optional fields so no frozen file changes; their risk class. Accept when the view tests find four of five seeded defects; otherwise neutral hooks inside views are not built.

**M15, the server for the IDE.** A method and a command for each new use case (0033 parity test), the `change` parameter, the events, refs, rename and read; G3 by policy, activated by the same rules as G2 on the verdicts recorded since M9. A client script with no CLI runs the whole sequence of M13 through `sherpa serve` and cancels a long call.

## Acceptance criteria

The pass is done when every statement below is true and I can re-run the evidence myself on a clean checkout. The criteria of the first pass still hold, amended as follows.

1. No freeze comes from a draft that the provenance replay does not reproduce.
2. No person's approval is of IR text: every packet passes `packet/language`; every approval is signed by a listed key with a role allowed for the gate, and names the hash of the packet shown.
3. Every freeze has a record: the policy's, with the eight conditions and their evidence, or a person's on an exception packet.
4. Each condition of the policy has a test that prevents the attestation when it is missing.
5. Every model role has a G0 case labelled by a program, or is marked unmeasured and can neither block nor attest.
6. Replay on a clean clone makes zero model calls and zero diffs. The cold proof gives at least 12 of 15 at the first check and 15 of 15 after repair, on scenarios and walks.
7. A version bump or a change that leaves slice and stub alone does not change the code hash.
8. One documented sequence takes a code-driven Change from a hand edit to G4 on both targets with at most two signed decisions and eight interactions; a platform-only Change does not touch the IR and carries the signature that says so.
9. The scenario writer's context never holds code, transitions or the diff reader's output, the intent it gets is written by the person and repeats no sentence of the reader, and a test proves each refusal. How much the code still shapes the intent through the questions is measured by E1, not excluded.
10. An intent that contradicts the code never produces an IR patch; every divergence between the code and the draft becomes a question.
11. Hand code that stays has a reason, an owner and a record; an edit that is not approved, changed after its approval, or fails its contract, fails G4; a seed that diverges from the IR is never current.
12. A hook that the IR does not declare, or a neutral hook that changes an observation, is refused.
13. E1 has run on both samples; its figures, negative controls, classification and the comparison with the manual port are in the stop reports.
14. Every stop report gives dollars, machine minutes, human decisions and minutes.

## How to work

As in the first pass. Schemas and gate contracts come before the code that uses them, and tests come first for gates, provenance and approvals. Prefer programs to model calls wherever the output is mechanical. Change prompts and packs only with G0 in place. Never claim a check passed without running it, and say plainly what was not verified. Where this brief states a limit (provenance, keys, what the thresholds prove, what the observations do not see), repeat it in the decision you record, so nobody reads the mechanism as more than it is. When this brief and a recorded decision disagree, or something essential is missing, say so instead of choosing silently.
