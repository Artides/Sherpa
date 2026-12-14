# sherpa audit: scalability, and compliance with spec-driven development practice

Snapshot: `develop` @ e4fdcfd, read at `/home/claude/sherpa`. I measured everything in a copy at `/home/claude/work-scale`; the benchmark scripts are in `/home/claude/work-scale/bench/`. I made no model call: the only runs that went through gates used `SHERPA_RECORDING` on throwaway copies under `/tmp`.

Where this report gives a `file:line`, it refers to `src/` in the snapshot.

## 0. Method and measurements

**Synthetic large projects.**
- `bench/make.ts N dest` makes the sample plus N **draft** copies of `notes.feature`. Each copy is about 950 YAML lines, about 190 elements and 9 scenarios, and `ir check` passes on it.
- `bench/makefrozen.ts N dest` makes N **frozen** copies, with a valid `frozen.hash`, a frozen copy and stored oracles. These copies enter `generate --plan` (about 20 units per feature per target) and the lock.

Timings are from in-process calls to the `api.ts` functions, so Node and `tsx` startup is excluded; startup adds about 0.35 s per CLI call.

| Operation (api) | sample (4 IR) | +10 features | +25 | +50 | Shape |
|---|---|---|---|---|---|
| `irCheck` (drafts) | 0.84 s | 1.7 s | 2.2 s | 4.9 s | linear, ~85 ms/feature |
| `status` (drafts) | 1.4 s | 5.4 s | 16.5 s | **52.2 s** | **quadratic** |
| `workspaceState` (drafts) | 1.6 s | 5.0 s | 16.5 s | **64.3 s**, heap 747 MB | **quadratic** |
| `status` / `workspaceState` (frozen) | — | 9.1 / 10.1 s | **33.1 / 31.9 s** | — | quadratic |
| `metricsOf(root, "CH-1")`, run before every flow step | — | 7.7 s | **29.1 s** | — | quadratic |
| `generatePlan ios` (frozen) | 0.2 s | 1.1 s | 2.3 s | 4.5 s (137 KB answer) | linear |
| `driftCheck` (frozen) | 0.4 s | 1.7 s | 3.7 s | 6.7 s, heap 507 MB | linear |
| `replayRun` (frozen) | 0.7 s | 3.3 s | 7.4 s | 14.8 s | linear, ~300 ms/feature |
| `mutationReport(notes.feature)` | 1.75 s, 87 mutants | | | | O(mutants × scenarios) per feature |
| `computeOracles(notes.feature)` | 0.76 s; vectors 47 KB + walks 238 KB | | | | per feature version |
| `Workspace.load` calls per `status` | 6 | 16 | 2 + files | 2 + files | one full re-parse per IR |
| `ssh-keygen -Y verify` | 6.7 ms each | | | | process spawn |

Other measurements:
- **Run logs.** 97 MB of `runs/*.jsonl` (200 runs × 1,000 call entries) take `status` from 1.7 s to 3.0 s, and `workspaceState`'s heap to **771 MB**.
- **Server.** `RpcServer.handle(workspace.state)` on the +10 project. A trivial `rpc.methods` sent 5 ms later was answered after **9.4 s**: the event loop is blocked (bench/server.ts).

Model-cost baselines taken from the repository:
- **M9 judge chain, run 3:** 60 files × 3 readings, $18.69, which is about $0.104 per file reading. Split: verifier $2.70, probe $5.17, high-risk reviewer $10.82.
- **E0 (M7):** the four sample files written, reviewed and frozen from nothing took **1,975 calls** (1,411 from the cache), **$10.55**, and **138 minutes of command time**. The feature alone took 780 calls, $2.24 and 53 minutes (docs/m7/report-m7.md:62-77).
- **The recording's G2 sweep on the sample:** about 105 calls in one reading. The feature's share is 30 trace, 18 coverage, 6 rule and 4 probe calls (`fixtures/recording.yaml`).

---

## 1. Findings, ranked

### S-1. `status`, `workspace.state` and the change-cost check re-parse the whole project once per IR (O(n²))
- **Area:** scalability · **Severity:** High · **Confidence:** MEASURED (table above) and VERIFIED-BY-READING.
- **Evidence.**
  - `metrics.ts:155-158`: `questionsOf(file.id)` calls `allQuestions(root, …)` once for every IR file.
  - `questions.ts:104-105`: `allQuestions` starts with `Workspace.load(root)`, which reads, parses and validates every IR and every frozen copy.
  - `metricsOf` is reached from `status()` (`api.ts:466`), from `workspaceState()` (`api.ts:1118`), and from `changeBudget()`/`changeCaps()` (`api.ts:1016`, `api.ts:1311`). Those two run before `flow read`, `scenarios`, `revise`, `verify`, `result-packet` and `result`.
  - `metrics.ts:170` also filters all run events once per file.
  - Effect: `workspaceState` does 18 full workspace loads at 14 IRs. It takes 52–64 s at 54 IRs, and a 29 s budget check runs before each flow step at 29 IRs.
  - `Workspace.load` is called 140 times across `src/` and nothing caches it. `ws.file(id)` and `dependents()` are linear scans inside loops.
- **Best practice.** Not a standards question. Interactive tools for large spec graphs are incremental: the language-server model of a parsed-document cache with invalidation on change.
- **Suggested engine change.**
  1. Hoist `allQuestions` out of the per-file map, and group by `subject.id`.
  2. Pass one `Workspace` through each use case instead of reloading.
  3. Add a `Workspace` cache keyed on the `(mtime, size)` stamps that `stampsOf` already computes, and invalidate it from `looked()`.
  4. Index `files` by ID.
  5. Compute change cost from `runs/<CH-n>.jsonl` alone (sum `costUsd`) instead of the full `metricsOf`.
- **IDE impact.** `workspace.state` is the tree's main call (docs/ide-guide.md). Until this is fixed the IDE must:
  - call it only on a `workspace` event, debounced, and never on a timer;
  - build its views from `workspace` deltas plus `ir.read` and `file.read`;
  - show a "refreshing" state instead of freezing.
  - Treat flow steps as taking at least the measured overhead, and tell the user so in progress text.

### S-2. "Reads are answered at once" is not true: synchronous reads block the server's single thread
- **Area:** scalability · **Severity:** High · **Confidence:** MEASURED (9.4 s stall at 14 IRs).
- **Evidence.**
  - `rpc.ts:1030` runs reads with `await run()`, outside the queue, but every engine function is synchronous fs + YAML.
  - While `workspace.state` runs, Node serves nothing else on that thread:
    - no answer to other clients;
    - no `rpc.cancel`, so a cancel cannot reach a long synchronous read;
    - no progress events of a running long write;
    - no WebSocket ping replies.
  - `tick()` (`rpc.ts:922-940`) runs `stampsOf`, `inboxList` (2 workspace loads) and `releaseDeadlines` synchronously every `--watch` seconds (default 30).
  - At +25 features a `workspace.state` alone (32 s) is longer than the tick period.
- **Suggested engine change.** Run reads in a `worker_threads` pool, or at least yield between per-file steps. Make `tick` skip a beat while one is still running. Fix S-1 first, because it removes most of the cost.
- **IDE impact.** Do not rely on server liveness for UI responsiveness:
  - Put a client-side timeout and an "engine busy" state on every call.
  - Never send a read in the same batch as a cancel.
  - Do not treat a missing ping or pong during a long read as a disconnect.

### S-3. `flow.status` is a "read" that writes signed state, outside the write queue; there is no cross-process locking
- **Area:** scalability / SDD-compliance (integrity of change control) · **Severity:** High · **Confidence:** VERIFIED-BY-READING. The race itself is INFERRED.
- **Evidence.**
  - `rpc.ts:249-256` declares `flow.status` with `reads: true`. It calls `flowStatus` → `api.changeStatus` → `look` → `guard` (`change/base.ts:116-122`). When `behindReason` finds a moved base, `guard` calls `saveChange(fallBehind(...))`. `fallBehind` *renames the Result's approval files* out of `.sherpa/approvals/` (`change/base.ts:98-104`).
  - Because it is a read, it runs concurrently with a queued write, and it emits no `workspace` event.
  - **The race.** While `signResult` applies a Result (`change/result.ts:406-412`), the IRs it freezes are kept in an in-memory `made` array, which is saved to the change record only at the end. A `flow.status` poll during the apply's `await`s (generate, G3 builds) therefore sees "X was frozen since the Change started". It marks the change `behind` and voids it, and then `signResult` overwrites the status with `result`. `scripts/ide-client.ts` is built around polling `flow.status`.
  - **Across processes:**
    - there is no file lock, no `O_EXCL` and no write-temp-then-rename anywhere (`store.ts:58-66` writes in place);
    - a CLI in a terminal and `sherpa serve` can interleave writes freely;
    - a crash during `writeFileSync` leaves a truncated YAML or lock file.
  - **IDs:** `CH-n` (`backport/change.ts:220`, `change/change.ts:166`) and `D-nnn` (`spec/decisions.ts:80`) are max+1 on local disk. Two developers on two branches both create `CH-5` / `D-014`, which collide on merge, in the change record and in the run log `CH-5.jsonl`.
- **Best practice.** IEC 62304 §8 requires that "a controlled item changes only through an approved change request" ([Jama](https://www.jamasoftware.com/requirements-management-guide/medical-devices/iec-62304/)). A status query that voids approvals breaks that.
- **Suggested engine change.**
  - Make `flow.status` pure: use `behindReason` and report `behind?` without saving. Have the IDE call `flow.rebase` or a new queued `flow.mark` explicitly.
  - Persist `made` incrementally inside `carry`.
  - Take an advisory lock file (`.sherpa/.lock`, `O_EXCL` with PID) for every write, in CLI and server alike.
  - Write files atomically (temp + `renameSync`).
  - Use collision-free IDs (`CH-<shortulid>` or `CH-<branch>-n`).
- **IDE impact.** Until fixed:
  - never poll `flow.status` while a write on the same change is in flight; use `stage` and `progress` events;
  - serialise all of the IDE's own calls per change;
  - warn if a CLI process is detected (`workspace` events with `by: "outside"` during a write).

### S-4. Model-call fan-out grows faster than the project: G2 coverage is features × brief requirements, every call is sequential, and cache keys hold whole files
- **Area:** scalability (cost and time) · **Severity:** High · **Confidence:** VERIFIED-BY-READING. The extrapolation is INFERRED from measured baselines.
- **Evidence.**
  - `g2.ts:261-263`: for each **feature**, one verifier call per non-out-of-scope statement of the **whole brief**. Incremental interviews (0172) add requirements to the same brief. With F features and R statements, one G2 sweep makes F × R coverage calls. The sample has R = 18; an app of 50 features with about 15 statements each gives 50 × 750 = **37,500 coverage calls per sweep**.
  - Per file the verifier also makes one call for each fact, for each rule plus each out-of-scope item, and for each sourced element (trace: 30 on the feature). The probe makes targets × 2 readings calls. On G3, `verifySkills` makes one call per model unit per checklist item (`g3.ts:430-445`, 7 items in the iOS pack).
  - Every model call is awaited in a `for` loop. There is no `Promise.all` over model calls in `src/core`, so wall time is the sum of the latencies. E0: 1,975 calls took 138 minutes, about 4.2 s per call.
  - The cache key is `hash(model, label, promptHash)` (`runner.ts:191-192`). Coverage, rule and probe prompts put the entire file plus required files in the system part (`g2.ts:241`, `g2.ts:268`). So any edit to a required file (a domain) invalidates the coverage and rule caches of *every* dependent feature.
  - G2 can repeat: up to `limits.g2Reviews` (3) reviews, plus the two-reading rule from M9 §4 ("doubles G2's cost").
- **Extrapolation.** E0 measured about $2.64 and about 35 minutes per file for a first freeze. For 50 features plus domains and ports, about 60 files: roughly **$160 and 35 hours of sequential command time** for the first freeze, *before* the F × R coverage growth.
  - Coverage: 37,500 Haiku calls at the E0 verifier rate (about $0.00014 per call) is only about $5. But at about 4 s per call it is **about 42 hours per sweep**, repeated after any domain change.
  - The judge chain at M9's $0.104 per reading: 60 files × 2 readings ≈ $12.5 per sweep. The high-risk reviewer is 58% of that cost with marginal recall 0.
- **Suggested engine change.**
  - Scope coverage per feature: map brief statements to features by program, through the brief's sections or `origin` refs, or batch all requirements into one structured call per feature.
  - Run independent judge calls in parallel with a bounded concurrency setting (`limits.parallelCalls`, respecting provider rate limits).
  - Key caches on the slice a call needs (the element plus its closure), not the whole file.
  - Report a predicted call count and cost before a gate starts (the plan already knows the labels).
- **IDE impact.**
  - Show "N calls, about $X, about T minutes" before `gate.run`, `flow.next`, `verify` and `resultPacket`, with an explicit confirm.
  - Show `progress.calls` and `costUsd` live.
  - Let the user pick which IRs to re-verify.
  - Cache nothing from judges client-side; the engine cache is authoritative.

### S-5. One Result signature approves an unbounded fan-out, and the Result is staged twice and applied once, each time running G3 builds
- **Area:** scalability (human review load and machine time) / SDD-compliance · **Severity:** High · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `carry` (`change/result.ts:198-287`) freezes the change's drafts. When the IR's version moved, it then **bumps and re-freezes every dependent** (`ws.dependents(change.ir)`, lines 211-224). After that it regenerates both targets and runs G3 for every `IR@target` whose code hash has no approval, plus G4.
  - A minor bump of a shared domain used by 50 features therefore yields **51 G2 approvals + up to 2 × (51 + compositions) G3 approvals under one signature**. The sample already shows 4 × G2 + 8 × G3.
  - The packet text (`resultText`) gives G3 as counts (tests, scenarios, findings), not code. Each dependent's behavior packet is inlined (`out.audit`), so the text grows linearly while still being one hash.
  - Machine time:
    - `resultPacket` → `staged()` copies the whole root (`cpSync`, `result.ts:294-296`). The skip list leaves out `build`, `.build`, `.gradle` and `DerivedData`, so G3 builds in the copy are **cold**. It does *not* skip `node_modules`, `Pods` or `.sherpa/cache/calls`, which is unbounded (S-13).
    - `signResult` stages **again** (`result.ts:396`) and then applies in the project, so G3 runs three times.
    - Each staging also copies `cache/units` and `cache/calls` back in full (`result.ts:302-306`).
- **Best practice.** Change control expects reviewable units: IEC 62304 Clause 6 gives each change request its own impact analysis and approval. Large-PR research and the AWS DevOps guidance ([DL.CR.2](https://docs.aws.amazon.com/wellarchitected/latest/devops-guidance/dl.cr.2-perform-peer-review-for-code-changes.html)) favour small, peer-reviewed changes. A single signature over dozens of artifacts is a rubber-stamp risk.
- **Suggested engine change.**
  - Cap the Result's scope: `limits.resultArtifacts`, above which the Result is split per dependent wave or needs a second signer.
  - Show per-artifact review status in the packet, with a "what you did not see" section.
  - Stage once and reuse the staged tree at signing by content hash, instead of re-staging.
  - Keep build caches in staging (copy-on-write or `--reuse`).
  - Skip `cache/calls`, `node_modules` and `Pods` from the copy, and link the cache instead of copying it.
- **IDE impact.**
  - Before asking for a Result, show the blast radius: dependents to bump, G2 and G3 count, estimated build minutes.
  - Present the packet as a checklist per artifact, so the user can open each G2 behavior packet and G3 diff.
  - Batch the long `flow.resultPacket` → `flow.result` pair with clear progress, and warn that signing re-runs the staging.

### S-6. A Result's signer role is not checked against every approval it will record, so the Result can apply part way
- **Area:** SDD-compliance (change control atomicity) · **Severity:** Medium-High · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `signResult` accepts a signer with `changeRoles(change.target)` = `owner | platform-expert:<edited target>` (`result.ts:398-399`, `backport/loop.ts:39`).
  - `carry` then records G2 approvals, which need `owner`, and G3 approvals on **both** targets, which need `owner | platform-expert:<that target>`, through `recordApproval` (`gates/approvals.ts`), and that throws on a missing role.
  - For a token change signed by `platform-expert:ios`, the iOS G3 approvals are written, then android's throws. The catch keeps "what was applied stays" (`result.ts:420-428`).
- **Suggested engine change.** Before signing, compute the roles every approval in the `ResultObject` needs, and refuse unless the signer holds them all. Better, make the Result transactional: apply in staging, then swap.
- **IDE impact.** Show which roles the Result needs, and only enable "Sign" for a key whose person has them (`approvers.list`).

### S-7. Intent adequacy has no hard gate: brief↔IR coverage and trace findings never block, the policy is shadow only, and a "pass" verdict needs no evidence
- **Area:** SDD-compliance / security · **Severity:** High · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `g2.uncovered` (a brief requirement not covered), `g2.untraced` (an element not following from its source) and `g2.unsupported` are all `blocks: false` (`g2.ts:216-227`, `g2.ts:271-283`, `g2.ts:302-310`). The only gate on "the IR captures the intent" is the person reading the packet.
  - The policy P1–P8 is computed and written but decides nothing (`docs/sherpa.md` §5.8). It refused all four files in E0 and has never attested.
  - Judge recall is 22/40 against a 36/40 criterion, with 8/20 false blocks (docs/sherpa.md §11.1).
  - The judges are asymmetric. A *blocking* finding needs program-checkable evidence (a quote found), but a *pass* needs nothing: `g3.ts:447` `if (result.output.holds) continue;`, and `g2.ts:239-255` only reads `breaks` subjects.
  - Repository content (IR descriptions, code that models wrote, citation excerpts, conventions) reaches judge prompts. `quoted()` plus `DATA_RULE` is a soft defense (`model/quote.ts:4-15`).
  - So a prompt injection in an IR description, or in a comment that the implementer wrote, can only push the judges toward "pass", which no program checks. This matters for a project that wants community contributions.
- **What is good.**
  - Mutation score on the IR does block below `limits.mutationScore` (`g2.ts:526-532`). That is spec mutation analysis, in line with mutation-adequacy practice ([Jia & Harman survey](https://web.eecs.umich.edu/~weimerw/2020-481F/readings/mutation-testing.pdf)).
  - The scenario writer's context is an allowlist that leaves out transitions and guards (0055). That is the right independence property for oracles.
  - Stored oracles are frozen.
- **Best practice.**
  - LLM judges show position, verbosity and self-enhancement biases. Agreement with humans is about 80% ([Zheng et al., MT-Bench](https://arxiv.org/abs/2306.05685)), so verdicts need calibration against labelled sets. G0 does this, but the gates do not require it.
  - OWASP LLM01 recommends "use deterministic code to validate adherence to these formats", human-in-the-loop for privileged operations, and adversarial testing that treats the model as untrusted ([OWASP LLM01](https://genai.owasp.org/llmrisk/llm01-prompt-injection/)).
  - Spec Kit's `/analyze` and Kiro's EARS requirements make requirement→artifact coverage an explicit checked step ([Kiro](https://kiro.dev/docs/specs/concepts), [Spec Kit](https://github.github.com/spec-kit/)).
- **Suggested engine change.**
  - Require evidence for a pass too: the elements or lines that satisfy the statement, checked to exist.
  - Make `g2.uncovered` blocking when the coverage verdict is "not covered" *and* a program-side map shows no element whose origin cites the requirement.
  - Add a deterministic RTM: brief statement ID → elements whose `origin` cites it → scenarios that exercise them (from interpreter traces) → units (`trace`) → tests (vectors and walks).
  - Add a G0 case with seeded injections in IR prose and generated code comments.
  - Strip comments from code before G3 judges read it.
- **IDE impact.**
  - Surface advisory coverage gaps as prominently as blocking findings, with a "not covered" panel per brief statement.
  - Show the policy's shadow verdict and its failing conditions next to every approval button.
  - Label judge passes as "unverified pass".

### S-8. No separation of duties: one key can write intent, sign Behavior, sign the Result and own every role, and signing is silent
- **Area:** SDD-compliance / security · **Severity:** Medium (High for regulated use) · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - Roles are `owner | port-owner:* | platform-expert:*` (`approvers.ts:17`). Nothing stops the person who signed the intent and Behavior from signing the Result, or the author of a draft from approving its G2. `approvers simulate` gives one person every role.
  - Over the server, a call without `key` signs with the settings key or `~/.ssh/id_ed25519` (`signing.ts:87-89`). With a passphrase-less key, any local process holding the WebSocket token can produce a person's signature with no human present.
  - The repository's own follow-up says so: only a Secure-Enclave key behind Touch ID "stops an agent on the same machine from signing" (docs/followups.md).
  - Note: the owner chose that anyone may approve any gate, including their own work, and leaves control to source control. This finding does not reverse that choice; it says what it costs against regulated practice.
- **Best practice.** "every change should be reviewed and approved by at least one other person before merging" ([AWS DL.CR.2](https://docs.aws.amazon.com/wellarchitected/latest/devops-guidance/dl.cr.2-perform-peer-review-for-code-changes.html)). SOC 2, IEC 62304 change approval, and SLSA's two-party review (source track) all assume distinct author and approver.
- **Suggested engine change.**
  - Record the author identity of each operation and decision. It is already partly in `decisions` and operations, but not signed.
  - Add an opt-in policy, `approvals.distinct: true`, that refuses an approval whose signer authored the intent or the draft.
  - Never fall back to `~/.ssh/id_ed25519` over the server: require an explicit key, and prefer `sk-ssh-ed25519` keys created with `-O verify-required`, which need a touch per signature.
  - Write the policy mode (solo or two-person) into every approval record.
- **IDE impact.**
  - Make the signing key explicit in the UI. Show "you authored this" on approval screens.
  - Never store or auto-fill the key path silently.
  - Offer a "request review from…" flow, even if the engine does not enforce it.

### S-9. Environment variables leak into generated code: replay fails on a machine with `SHERPA_IOS_DEVICES` set
- **Area:** SDD-compliance (determinism) · **Severity:** Medium · **Confidence:** MEASURED.
- **Evidence.**
  - `settings.ts:163-169` gives process environment variables precedence over the committed value for **project-scope** settings, as well as for machine settings.
  - `devices` (iOS, scope `project`) enters `appScope` and so unit keys (`generate/plan.ts:433`).
  - `SHERPA_IOS_DEVICES=iphone sherpa replay --root <copy>` exits 1, with 9 iOS files in `wouldWrite` and `lockChanges: true`. `drift` reports `stale`.
  - Also `localeCompare` without a locale in ordering (`generate/plan.ts:121`, `generate/plan.ts:604`). This is INFERRED, low risk with ASCII IDs.
- **Best practice.** Reproducible builds: the output is a function of committed inputs only. SLSA provenance must "describe … top-level inputs" ([SLSA v1.0](https://slsa.dev/spec/v1.0/onepage)).
- **Suggested engine change.**
  - Project-scope values come only from `.sherpa/config.yaml`, or an override requires an explicit flag, like `SHERPA_IDENTITY_OVERRIDE`.
  - Record resolved settings in the lock.
  - Use `localeCompare(b, "en")` or a byte compare.
- **IDE impact.** Show where each setting comes from (`target.show` already reports `source`) and flag env overrides of project-scope fields in red.

### S-10. Windows would break at once: CRLF makes every generated file drift, paths are POSIX-only, and CI runs only on ubuntu
- **Area:** scalability (platforms) · **Severity:** High for the planned Windows IDE · **Confidence:** MEASURED (CRLF) and VERIFIED-BY-READING (paths).
- **Evidence.**
  - Converting one generated Swift file to CRLF gives `drift` → `edited`, `replay` → `wouldWrite` (measured).
  - There is no `.gitattributes`, so Git for Windows' default `core.autocrlf=true` makes every generated file "hand-edited". G4's drift layer and the pre-commit hook then refuse everything.
  - IR drafts behave the same way: `handEdited` compares `sha256(text)` with the operation log (`ir/operations.ts:120-125`), so `ir/hand-edited` fails G2.
  - POSIX assumptions, 14 in all, for example:
    - `d.file.startsWith(".sherpa/ir/")` in `g2.ts:518`, which never matches the `\`-separated `relative()` output on Windows;
    - the `COPY_SKIP` regex in `result.ts:290`;
    - `rel.split("/")` in `eval/run.ts:243`;
    - `sh -c` for notify (`questions.ts:261`, `hand/hand.ts:334`).
  - Signing needs `ssh-keygen -Y` (OpenSSH ≥ 8.0) and `git` on `PATH`.
- **Suggested engine change.**
  - Commit `.gitattributes` with `* -text` for `generated/**`, `.sherpa/**` and `sherpa.lock.json`, or normalise EOL before hashing.
  - Use `path.posix` for every repo-relative path.
  - Add `windows-latest` and `macos-latest` to the CI matrix.
  - Replace `sh -c` with a spawn of an argument vector.
- **IDE impact.** The Rust IDE targets Windows. It must:
  - spawn the engine with a POSIX-normalised root;
  - set `core.autocrlf=false` for the repository, or refuse with a clear message;
  - detect a missing `ssh-keygen` or `git` at startup.

### S-11. The audit trail and gate decisions depend on gitignored, machine-local run logs, and the Result text is not kept
- **Area:** SDD-compliance (audit, reproducibility) · **Severity:** Medium · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `.gitignore` excludes `**/.sherpa/runs/` and `**/.sherpa/cache/`.
  - Yet `reviewsSpent` (`g2.ts:648`) counts G2 reviews from `runEvents(root)`. That count is the M7 §14 exit rule that sends blocking findings to a person, so it changes behaviour per machine.
  - Policy P8 (`policy.ts:205`, `policy.ts:366`) reads budget and iteration stops from run logs, so the "shadow verdict" differs between a laptop and a clean clone.
  - `lastGates`, G4 status in `status`, lead times and change cost all come from the same local logs.
  - The Result: `ResultRecord` keeps `hash, by, at, signer, signature, fate, approvals, frozen` (`result.ts:400`). It does **not** keep the `ResultObject` or the text the person read. The packet can only be re-made by re-staging against a project that has since moved.
  - Gate approvals do keep their packet object (`approvals.ts:135-136`), and voided approvals are moved, not deleted (`change/base.ts:98-104`). Both are good.
- **Best practice.**
  - IEC 62304 configuration management: every change "is verified, traced, and logged in status accounting" ([Jama](https://www.jamasoftware.com/requirements-management-guide/medical-devices/iec-62304/)).
  - OpenSpec archives each change folder, with proposal, deltas and tasks, into `changes/archive/` ([OpenSpec](https://raw.githubusercontent.com/Fission-AI/OpenSpec/main/docs/overview.md)).
- **Suggested engine change.**
  - Write the gate-relevant facts (review counts, stops) into committed records: the findings file, or `changes/CH-n/`.
  - Persist `ResultObject` plus the rendered text under `.sherpa/changes/CH-n/result-<hash>.md`.
  - Commit a compact per-change cost summary.
- **IDE impact.** Show "computed from this machine's logs" on metrics and on the policy's P8. Render a historical Result from the stored file, not by re-staging.

### S-12. `status` and `workspace.state` report approvals that the gates do not count
- **Area:** SDD-compliance (truthful UI) · **Severity:** Medium · **Confidence:** MEASURED.
- **Evidence.**
  - `status()` (`api.ts:452`) computes `g2` with `approvals.find(...artifactHash)` and no signature, approvers or role check. `metricsOf`'s `g3` map does the same (`metrics.ts:193`).
  - G1 uses `findApproval`, which verifies.
  - On a fresh copy of the sample (unsigned, unratified records), `status` shows `G2-notes.domain-a7d80409ada7` and three more as the G2 approvals, while G1 shows `None`, and the gates would not count those G2 approvals.
- **Suggested engine change.** Use `findApproval` (verified, role-checked) everywhere a client is told something is approved. Cache the verification per record hash, because each one spawns `ssh-keygen` (6.7 ms).
- **IDE impact.** Do not trust `irs[].g2` until fixed. Cross-check with `gate.run`'s human layer, or show "recorded (unverified)".

### S-13. `.sherpa/` grows without bound, both what is committed and what is local
- **Area:** scalability · **Severity:** Medium · **Confidence:** MEASURED / VERIFIED-BY-READING.
- **Evidence.**
  - **Committed per feature version:** frozen copy (about 40 KB) + `vectors.json` (47 KB) + `walks.json` (238 KB) + scenarios + approval (up to 22 KB) + policy verdict + views. That is about 350 KB per version, so 50 features × 10 versions ≈ 175 MB in git history.
  - **Operation logs** append forever. `write` operations hold whole files (`operations.ts:12-16`).
  - `frozenByHash` reads and hashes **every** frozen copy of the project for each replay (`operations.ts:103-116`), so replay costs drafts × history.
  - **Local:** `cache/calls` is never pruned (there is no eviction code in `src/`), and it is copied into and out of every Result staging. `runs/` is never rotated: 97 MB of logs gives a **771 MB heap** in `workspace.state`.
- **Suggested engine change.**
  - Compress the oracles, or store walks as seed plus checksum and recompute them on demand (they are deterministic). Keep full records only for the latest frozen version.
  - Compact operation logs at freeze, keeping hashes and the replayable chain since the last freeze.
  - Add `sherpa gc` with an LRU or age policy for `cache/` and rotation for `runs/`.
  - Stream run logs instead of `readFileSync().split`.
- **IDE impact.** Show `.sherpa` size and cache size in a settings panel, with a "clean cache" action once `gc` exists. Avoid `file.read` on oracles; it is capped at 4 MiB.

### S-14. Budgets: no default cap on a change, per-run caps reset per command, and caps are checked only between steps
- **Area:** scalability (cost) · **Severity:** Medium · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `capsOf` returns `undefined` when `budgets.change` is absent (`change/session.ts:118-121`), and the sample has none.
  - `budgets.run/ir/gate` count only the current run's log. Outside flows the run ID is `run-<timestamp>` per command or RPC call (`api.ts:132`), so `budgets.ir: 2` resets with every `gate run`.
  - Change caps are checked *before* `verify`, `result-packet` and `result` (`api.ts:1271-1286`), which can each fan out to N G2s and 2N G3s (S-5) within one step.
  - The staging copy skips `runs/`, so inside staging `budgets.run` sees spending of zero.
  - The owner's standing instruction removed budget stops on model runs (docs/m9/report-m9.md:159).
- **Suggested engine change.**
  - A conservative default `budgets.change` (for example soft $5, hard $20), proportional to the predicted call count (S-4).
  - Pass the change's spent total into the staging runner.
  - Check `spent + predicted(step)` before a step, not only `spent`.
- **IDE impact.** Always show the change's running cost and its caps. Ask before a step whose prediction crosses the soft cap.

### S-15. Server protocol robustness: no backpressure, no event sequence or replay, and the watch does not cover generated or native code
- **Area:** scalability · **Severity:** Low-Medium · **Confidence:** VERIFIED-BY-READING.
- **Evidence.**
  - `serve.ts:102` calls `socket.write` and ignores its return value, so a slow client grows memory without limit. The stdio transport is the same.
  - Each run-log entry is broadcast as a `log` event to every subscriber.
  - Events carry no sequence number, so a client that reconnects cannot ask what it missed.
  - `stampsOf` watches only `.sherpa/` (`ide.ts:70-88`). Hand edits under `generated/` (drift) and `native/` produce no event.
  - What is good:
    - protocol versioning (major equal, minor ≤);
    - a 16 MiB frame cap;
    - the token, Origin and loopback checks;
    - unknown parameters refused;
    - private-key guard on the way out.
- **Suggested engine change.**
  - Drop or coalesce `log` and `progress` events when `writableLength` exceeds a threshold.
  - Add a monotonic `seq` to events and an `rpc.since` method.
  - Add `generated/` and `native/` stamps, cheap with `mtime`, behind a capability flag.
  - Expose queue state through `rpc.calls`.
- **IDE impact.**
  - Subscribe only to the needed events (`rpc.hello {events: […]}`).
  - Run `drift` on save of files under `generated/` and `native/`, since the engine will not tell you.
  - Re-fetch `workspace.state` after reconnect.

### S-16. The agent loop through `claude-code` re-sends the whole transcript every turn
- **Area:** scalability (cost) · **Severity:** Low-Medium · **Confidence:** INFERRED from `model/claude-code.ts:35-48` and `runner.ts:278-305`.
- **Evidence.** Each turn of `runner.loop` is a fresh `claude -p` with the full concatenated transcript (`promptCaching: false`). Input tokens grow O(turns²), with up to `limits.implementerTurns` 30 turns of about 40k context. That is cheap on Haiku but about $2 per unit on the Sonnet escalation.
- **Suggested engine change.** Summarise or trim tool results from earlier turns. Prefer the `anthropic` provider with caching for loops. Measure tokens per turn in metrics.
- **IDE impact.** Show tokens per turn in the progress of `generate`.

### S-17. The deterministic layers are linear but recomputed from scratch on every call
- **Area:** scalability · **Severity:** Low-Medium · **Confidence:** MEASURED.
- **Evidence.**
  - `irCheck` costs about 85 ms per feature, plan about 90 ms, replay about 300 ms. Mutation is O(mutants × scenarios) per feature: 1.75 s at 87 mutants. Oracles take 0.76 s per feature.
  - Nothing is memoised across calls, so every gate, `generate.plan`, `drift` and `replay` re-parses and re-validates everything (AJV plus YAML dominate the profile).
  - What is good: the gates stop at the first failing layer, so deterministic checks always run before model calls.
- **Suggested engine change.** Cache per-file parse, validate and check results by content hash, and invalidate dependents through the linker graph.
- **IDE impact.** Debounce `ir.check` on edit. Run it per file once the engine offers per-file checks.

---

## 2. Comparison with current SDD practice

| Practice | Reference | sherpa | Gap |
|---|---|---|---|
| Spec as source of truth; code regenerated, not edited | Tessl "spec-as-source" ([Tessl](https://tessl.io/registry/spec-driven-devlopment/spec-as-source/files/rules/spec-as-source.md)) | Strong: lock, drift, pre-commit hook, replay in CI on a clean clone | Determinism leaks (S-9) and CRLF (S-10) |
| Phased artifacts with explicit gates (requirements → design → tasks) | Kiro: three files per spec, each phase done before the next ([Kiro](https://kiro.dev/docs/specs/concepts)); Spec Kit: Specify → Plan → Tasks → Implement ([Spec Kit](https://github.github.com/spec-kit/)) | Stronger: gates G0–G5 are programs; interview → brief → IR | Intent gates advisory (S-7) |
| Testable requirement notation | Kiro EARS: "WHEN [condition] THE SYSTEM SHALL [behavior]" | Executable IR (CEL, state machines) + scenarios with interpreter-computed vectors (model-based testing) | Brief statements stay prose; their link to the IR is judged by an LLM, not computed |
| Change deltas and archive | OpenSpec: delta specs ADDED/MODIFIED/REMOVED; changes archived with date ([OpenSpec](https://raw.githubusercontent.com/Fission-AI/OpenSpec/main/docs/overview.md)) | `ir bump` with impact report; change records `CH-n`; frozen copies | Result text not archived (S-11); colliding sequential IDs (S-3) |
| Cross-artifact consistency check | Spec Kit cross-artifact analysis | Linker plus deterministic checks across files: good | Brief ↔ IR consistency not deterministic |
| Requirements traceability matrix | IEC 62304; notified bodies expect "a traceability matrix linking requirements to protocols, reports and test data" ([Jama](https://www.jamasoftware.com/requirements-management-guide/medical-devices/iec-62304/)) | Pieces exist: element `origin`, unit `trace` IDs, vectors per scenario, G3 "traced" counts | No single exported RTM; brief → element hop is LLM-judged (S-7) |
| Spec adequacy | Mutation adequacy ([Jia & Harman](https://web.eecs.umich.edu/~weimerw/2020-481F/readings/mutation-testing.pdf)) | **Ahead of the field**: IR mutation score blocks at G2; equivalence refuted by random walks; scenario writer kept away from transitions | Adequacy against *intent* is not covered: a held-aside expectation check exists (`expect transcribe/check`) but is not a gate |
| Change control and separation of duties | AWS DL.CR.2; SOC 2; IEC 62304 change approval | Approvals bound to artifact and packet hashes; signed approvers chain | One person may hold every role (S-8); scope of one signature unbounded (S-5); partial apply (S-6) |
| Provenance | SLSA Build L2: provenance signed and tied to dedicated infrastructure; L3: signing secrets kept from build steps ([SLSA v1.0](https://slsa.dev/spec/v1.0/onepage)) | Lock records model, promptHash and provider per unit; operation log "is not a cryptographic proof" (by its own comment) | Nothing is signed by a build platform; G3 and G4 evidence produced on a laptop; consider in-toto attestations of `generate` and G3/G4 produced in CI |
| LLM-as-judge practice | Biases and about 80% human agreement ([MT-Bench](https://arxiv.org/abs/2306.05685)) | G0 calibration, canary, two-reading rule, evidence for blocks | Evidence not required for passes; reviewer cost-heavy with marginal recall 0 |
| Prompt-injection defenses | OWASP LLM01: segregate untrusted content, deterministic output validation, human-in-the-loop, adversarial testing ([OWASP](https://genai.owasp.org/llmrisk/llm01-prompt-injection/)) | `<data>` quoting, schema validation, quote checks, tools disabled in `claude -p`, implementer tools path-restricted, secrets and PII refused (`redact.ts`) | No adversarial G0 case; passes not validated (S-7) |

**Redaction note** (`model/redact.ts`). Any e-mail address anywhere in a prompt refuses the call (exit 5). That is safe, but it will refuse IRs or briefs that legitimately contain support e-mails, privacy-policy URLs with addresses, or test fixtures. The IDE should show exit 5 with the offending kind and location (the `leaks` field) and suggest a reference instead.

**Secrets and keys.** Keys are always paths; key material is refused at the parameter level (`rpc.ts:644`) and in the outgoing guard. Secrets are references (`keychain:`, `env:`, `file:`), and resolved values are registered and redacted from prompts and tool output. This is sound. The residual risk is S-8: a silent default key, and passphrase-less keys signing over the server.

---

## 3. What an IDE driving `sherpa serve` should do now

1. **Cache and refresh.** Refresh the tree only from `workspace` events, debounced, and never poll `workspace.state` or `flow.status` during a write (S-1, S-2, S-3). Detect `generated/` and `native/` edits yourself (S-15).
2. **Guard.**
   - Show predicted calls, cost and time and ask for confirmation before `gate.run`, `flow.next`, `flow.verify`, `flow.resultPacket` and `flow.result` (S-4, S-14).
   - Before signing, check that the signer has every role the Result needs (S-6).
   - Make the key explicit, and show "you authored this" (S-8).
3. **Show honestly.**
   - Label approvals from `status` as unverified until S-12 is fixed.
   - Show advisory coverage and trace gaps and the shadow-policy verdict beside every approve button (S-7).
   - Show the Result's blast radius as a per-artifact checklist (S-5).
4. **Batch.** Serialise the IDE's own writes per change, and run long steps one at a time with `progress`. Subscribe to a minimal event set.
5. **Platforms.** On Windows, check `core.autocrlf`, `ssh-keygen -Y` and `git` at startup, and refuse to operate on a CRLF checkout (S-10).

## 4. Reproduction

```sh
cp -r /home/claude/sherpa /home/claude/work-scale && cd /home/claude/work-scale && npm install
npx tsx bench/make.ts 25 /tmp/s25        # draft copies
npx tsx bench/makefrozen.ts 25 /tmp/f25  # frozen copies with oracles
npx tsx bench/bench.ts /tmp/s25          # check, status, workspace, vectors, replay
npx tsx bench/bench2.ts /tmp/f25         # check, plan, drift, replay
npx tsx bench/count.ts /tmp/f10          # Workspace.load calls per use case
npx tsx bench/server.ts /tmp/f10         # event-loop stall
npx tsx bench/m.ts /tmp/f25              # change-cost check before each flow step
SHERPA_IOS_DEVICES=iphone npm run sherpa -- replay --root <copy of examples/notes>   # S-9
# S-10: sed -i 's/$/\r/' on one generated file of a copy, then drift / replay
```

## Sources

- GitHub Spec Kit: https://github.github.com/spec-kit/ ; https://developer.microsoft.com/blog/spec-driven-development-spec-kit/
- Kiro specs: https://kiro.dev/docs/specs/concepts ; https://kiro.dev/docs/specs/feature-specs/
- OpenSpec: https://raw.githubusercontent.com/Fission-AI/OpenSpec/main/docs/overview.md ; https://github.com/Fission-AI/openspec
- Tessl spec-as-source: https://tessl.io/registry/spec-driven-devlopment/spec-as-source/files/rules/spec-as-source.md ; https://docs.tessl.io/introduction-to-tessl/specifications
- SLSA v1.0: https://slsa.dev/spec/v1.0/onepage ; in-toto/SLSA roles: https://blogs.eclipse.org/post/mika%C3%ABl-barbero/understanding-software-provenance-attestation-roles-slsa-and-toto
- AWS Well-Architected DevOps Guidance DL.CR.2 (peer review, separation of duties): https://docs.aws.amazon.com/wellarchitected/latest/devops-guidance/dl.cr.2-perform-peer-review-for-code-changes.html
- IEC 62304 overview (traceability, configuration management, change control): https://www.jamasoftware.com/requirements-management-guide/medical-devices/iec-62304/
- OWASP LLM01 Prompt Injection: https://genai.owasp.org/llmrisk/llm01-prompt-injection/ ; https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html
- Zheng et al., Judging LLM-as-a-Judge with MT-Bench and Chatbot Arena: https://arxiv.org/abs/2306.05685
- Jia & Harman, An Analysis and Survey of the Development of Mutation Testing: https://web.eecs.umich.edu/~weimerw/2020-481F/readings/mutation-testing.pdf
- Repository sources used for cost baselines: `docs/m9/report-m9.md` §6 and §9.3, `docs/m7/report-m7.md` (E0 table), `docs/sherpa.md` §11.
