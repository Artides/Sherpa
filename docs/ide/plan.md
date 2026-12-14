# Sherpa IDE: implementation plan and session brief

**Status:** proposed, 2026-12-14 (revised the same day against `develop`). **Owner:** William (mobliam). **Engine state this plan was written against:** repository `Artides/Sherpa`, branch `develop`, commit `b0d2318` or later, protocol 1.1.0. `docs/sherpa.md` and `docs/ide-guide.md` were re-aligned to `src/` in the same change that added this file. **Amended 2026-12-14** with the owner's decisions recorded in `docs/followup/plan.md` (section 0.4 below): v1 is macOS-only, and the engine's roles, mandatory signatures and three-signature model are going away.

This file is both the plan and the brief for the session that implements it. If you are that session: read sections 0 to 4 before anything else, then do what section 0.3 says.

---

## 0. Your role and how to work

### 0.1 Role

You are a senior software architect and Rust engineer. You build **Sherpa IDE**: a lightweight desktop application, written in Rust, through which a developer does spec-driven development of native mobile apps with the Sherpa engine. The engine is headless and already exists in this repository (TypeScript, `src/`). It stays usable alone as a CLI. The IDE is a **separate tool in the same repository** and is only a client of the engine.

### 0.2 Rules that hold for the whole work

1. **IDE only.** Do not change anything outside `ide/` and `docs/ide/`, except CI workflow files that build and test the IDE. Do not change the engine, its schemas, prompts, packs, tests or documents.
2. **Gaps become follow-ups.** When the protocol lacks something the IDE needs, do not work around it by reading or writing engine internals. Write an entry in `docs/ide/followups.md` (format in section 11), make the IDE degrade in a stated way, and go on. The owner changes the engine later and the IDE is re-aligned then.
3. **The code is the truth.** `docs/sherpa.md` and `docs/protocol.md` describe the engine; where they and `src/` differ, `src/` is right. Record each difference you find in `docs/ide/followups.md` under "Documents".
4. **Say what is checked and what is assumed.** In every report, separate what you verified by running it from what you believe.
5. **No model spend without the owner.** Develop and test against recorded model answers (`SHERPA_RECORDING`) and copies of `examples/notes`. Ask before any run that calls a real model.
6. **Thin milestones with a stop report.** Work one milestone of section 9 at a time. At the end of each: run its acceptance checks, write `docs/ide/reports/<milestone>.md` (what was built, what each check showed, what failed, new follow-ups, questions for the owner), commit, and stop for the owner unless the milestone says it may continue.
7. **Git.** Work on branch `ide/main` cut from `develop` (pull `develop` first). One commit per coherent step. Commit with the git identity configured on the machine that runs this session (the person who runs it is the author), unless the owner says otherwise. Never push, never merge, never commit to `develop` or `main`.
8. **Language.** Product UI, code, comments and documents in English.
9. **Decisions.** Record each architectural decision in `docs/ide/decisions/NNNN-<slug>.md` (context, decision, alternatives refused and why), numbered from 0001. The engine's `docs/decisions/` is not yours to write.
10. **Toolchain.** If Rust is missing, install it for the current user with rustup (the official installer from rustup.rs, or `brew install rustup` on macOS), never with `brew install rust`, which ignores `rust-toolchain.toml`. Say in the I0 report what you installed. Install nothing system-wide.
11. **Fast-moving facts.** Toolkit and language-server facts in this plan (section 8) come from general knowledge and may be out of date. Check current documentation and release notes before relying on any of them, and cite what you checked in the spike report.

### 0.3 Before you write code

1. Read the materials of section 2.
2. Reply with: your assumptions; the questions whose answer would change the plan; anything in this plan that the code contradicts. If a question blocks milestone I0, wait for the answer. Otherwise state the assumption you take and start I0.


### 0.4 Owner decisions of 2026-12-14 that shape this plan

An audit of the engine produced `docs/followup/plan.md`, which a later session executes **after** this IDE is built: Stream S changes the engine, then Stream I re-aligns the IDE. Until then you build against the engine **as it is today**, but do not invest in what the decisions remove. **There is no backward compatibility to keep** (owner, 14 December, OD-30 of `docs/followup/plan.md`): the app is being created, the engine's protocol and files will change as the engine needs, and the IDE is re-aligned **once, as the last step**, after the engine rewrite and after the engine's gaps are closed:

1. **Platforms: macOS only for v1.** Linux and Windows are follow-ups. Keep the code portable, and do not add Linux- or Windows-specific work, CI gates or packaging (decision D5 below is amended).
2. **No roles in the target engine.** `owner`, `port-owner:<port>` and `platform-expert:<target>` will be removed: anyone with access to the repository may do anything, and git review judges correctness. Build no client-side role checks or role administration. Show `waiting.who` and the engine's refusals as they come.
3. **Signatures become optional.** An approval will be a recorded act bound to the packet hash, with identity from git, and SSH signing an opt-in project option. Today's protocol still needs a key, so keep signing working, but behind one small module. Build no key-management UI beyond the key path setting.
4. **One human green light per flow.** The target replaces the brief, intent, Behavior and Result signatures, and G3 approvals, with a **single green light** to write native code, proposed only when the spec is high-confidence. Before it, the AI iterates with the person through questions. After it, only program gates run, and a failure returns the flow to iteration. Release (G5) keeps its own act. Build the packet-and-approve drawer as **one generic component** ("approve this packet"), not as one screen per kind of signature.
5. **Everything is resumable** after any interruption, crash or request. The IDE must also resume cleanly after a restart: re-read state, never assume it, and keep the person's typed text.
6. **`flow.status` will become a pure read.** Until then, never call it, or `workspace.state`, while a write of the same project is running: refresh on events.
7. **Change and decision IDs will become GUIDs** (UUIDv7, for example `CH-0193c1f2-7c4e-7a1b-9d3e-4f5a6b7c8d9e`). There are no old IDs to support after the change: do not parse IDs at all (never as numbers), treat them as opaque strings, and always show the title beside the ID (a short form, the first 8 hex digits, may be shown where space is tight).
8. **The protocol will change as the engine needs**, with no version choreography, no deprecated aliases kept and no compatibility with today's engine. The IDE is re-aligned **once, at the end, in Stream I**, against the engine as it is then (a native Rust binary). Keep the bindings generated from `rpc.describe` (rule 2 of section 3), so that the re-alignment is mechanical: a regeneration (or, per Stream I, a switch to the engine's shared `sherpa-protocol` crate) plus the screens listed in Stream I. Build no version-skew handling, capability negotiation or support for several engine versions.

9. **The user never edits the IR** (owner, 14 December). An IR change is only the result of one of the two flows (spec or code). The IR view is always read-only, draft or frozen, with two doors: **Propose change…** (a spec flow from an intent) and **Edit the code** (flow B). The element edit of 7.5 ("Edit a draft"), its tray, "Start a flow from this edit" and "Open next version…" (`ir.bump`) are removed from the UI. A new draft version is the result of the flow that changes the file. The code behind them stays, unused, until the engine side is decided in `docs/followup/plan.md`. **Rename and quick-fix are spec flows too** (owner, 14 December): keep the preview (`ir.refs`) and the derived-name choices, but the act is **Propose this rename…** / **Propose this fix…**, which opens the existing spec-flow start dialog prefilled with the intent (for example "Rename Note to Memo"). The direct `ir.rename` call is no longer offered in the UI. A deterministic refactor step inside a spec flow is engine follow-up S1-18. Visual guidance: `docs/ide/design-alignment.md` (milestone I8b).

If something in the rest of this plan conflicts with these points, these points win. Note the conflict in your milestone report.


### 0.5 Known engine defects that touch your tests now (added 2026-12-14)

The audit in `docs/followup/audit/` found defects in today's engine. They are fixed in Stream S of `docs/followup/plan.md`, and the IDE is then re-aligned in Stream I (phase I-1 rewrites rules 3.5, 3.7 and 3.10 of section 3 to the fixed engine). **Do not reopen finished milestones for them, and build no UI guard for them**: the team does not use the IDE before Stream I (owner decision OD-16). What you do is keep your tests honest:

1. **C-4, `flow.status` writes.** It is declared a read, but during a signed Result being applied it can mark the flow behind and delete the signed Behavior. In tests, do not call `flow.status` or `workspace.state` for a project while a long write on it is running. Wait for the call's result or the `stage` event `finished`. Rule 3.5 is read in this light until I-1 rewrites it, and 0.4 point 6 wins over it.
2. **C-5, a stale staged packet dead-ends the flow.** If the Result changes between staging and signature, `flow.approve` is refused and `flow.next` runs nothing. Rule 3.7's restage fallback works only when nothing moved. Do not write a test that relies on recovering from a moved Result. If you hit it, mark the test as an expected failure citing C-5.
3. **S-2, long reads block the server.** Reads are synchronous, and a large `workspace.state` blocks every other call. Rule 3.10's "reads answer at once" does not hold on large projects. Keep reactivity tests on the sample copy, and do not treat a slow read as an IDE bug.
4. **C-2, hand edits overwritten (I5 and I6).** During an in-place flow B, `generate` or another flow's Result rewrites the person's edit from the cache, and a `discarded`/`absorbed` Result also reverts other edited files on the same target. C-6 adds that an exception `freeze` reports "absorbed" and reverts the edit. In flow-B and hand-code tests, do not run `generate` or a second flow on the same target while a flow B is open. Expected failures cite C-2/C-6.
5. **N-1, the sample parks on 2026-12-24.** The sample's question `Q-1` has no answer, so from that date every IR of `examples/notes` is parked under the real clock: approvals and freezes exit 3. Your test harness prepares copies with `approvers.simulate`. Make it also answer `Q-1` on each copy (`question.close` with the brief `notes`, question `Q-1`, answer "No, archived notes are not shown anywhere.", the owner's answer) so live tests keep working after that date. Never do this in `examples/notes` itself.

The audit tests that reproduce C-1…C-9 are in `docs/followup/audit/correctness.test.ts`. Read them if a behaviour looks like an IDE bug.
---

## 1. Goal, scope, non-goals

### 1.1 Goal

A developer opens a Sherpa project in the IDE and can run **both flows end to end** without a terminal:

- **Flow A, specification to code:** interview or typed intent or direct IR edit, the brief, the questions, Behavior, one signed Result, G4.
- **Flow B, code to specification to code:** the developer edits generated native code in the IDE's editor, the IDE starts the flow with the diff, the developer answers the reader, writes the intent, signs Behavior, resolves divergences, signs the Result.

The IDE shows, at every moment, **whose turn it is and what the one next act is**. It never decides the order of steps: the engine does (`flow.status`, `flow.next`).

### 1.2 In scope for v1 (owner's decisions, 2026-12-14)

| # | Decision |
| --- | --- |
| D1 | Written in Rust with a **pure Rust GUI**: no webview, no Electron, no Tauri. The toolkit is chosen by spike S1. |
| D2 | The native code is edited **inside the IDE** (embedded code editor). Spike S2 explores IntelliSense-style completion and diagnostics for Swift and Kotlin in that editor. |
| D3 | v1 screens: project tree, flow panel, questions and approvals inbox with packets and signing, IR view (YAML through `ir.edit`, Markdown, references, rename, bump), code and diff view with the editor, **storyboard canvas**, **hand code and drift**. |
| D4 | **IDE only.** Protocol 1.1.0 as it is. Gaps go to `docs/ide/followups.md`. |
| D5 | Platforms: **macOS only for v1** (amended 2026-12-14; it was macOS, Linux and Windows). Linux and Windows are follow-ups; keep the code portable. |
| D6 | The IDE **spawns the engine**: `sherpa serve --root <project>` over standard streams, with the Node and the `sherpa` found on the machine; a setting overrides both paths. |
| D7 | The IDE lives in `ide/` of this repository as its own Cargo workspace. The engine's `package.json`, build and tests do not depend on it. |

### 1.3 Not in v1

- Targets and release screens (`target.*`, `release.*`, G5). Show only a read-only status line from `status`.
- Evaluation screens (G0, canary, judges), metrics, run-log console. Show only: which roles G0 blocks (`eval.blocked`) when that is why a step fails, and the three numbers of a flow (`flow.cost`).
- Approver administration (`approvers.sign`, `approvals.ratify`). Show `approvers.list` read-only so the person knows why they can or cannot sign.
- A chat with a model outside the flows. Every model call is a step of the engine.
- Building, running or debugging the app on a simulator or device.
- Editing files the engine owns by any path except engine methods (section 3).

---

## 2. Read first

In this order:

0. `CLAUDE.md`: commands, test conventions and invariants of the repository.
1. `docs/sherpa.md`: the engine as it is today. All of it; sections 1, 2, 6 and 9 twice.
2. `docs/ide-guide.md`: what the engine expects from an IDE (call sequences, `waiting`, events, suggested screens).
3. `docs/protocol.md`: the wire format, every method, event and error. It is generated from `src/server/rpc.ts`.
4. `scripts/ide-client.ts` and `test/ide-client.test.ts`: a minimal client that drives flow B to `done` with every signature over the server. Your Rust client must do at least what this does.
5. `src/server/rpc.ts`, `src/server/serve.ts`, `src/core/flow/`, `src/core/backport/`, `src/core/ide.ts`, `src/core/workspace.ts`, `src/core/projections/`: to settle what the documents leave open.
6. `examples/notes/`: the sample project you test against. `docs/followups.md`: what the engine still lacks (real keys, the sample's state).
7. `docs/ir-reference.md` and `schemas/ir/*.schema.json`: the IR, for the IR view and the storyboard.

The earlier IDE prototypes (HTML mock-ups made before the engine was rewritten) are **not in the repository**. Everything this plan keeps from them is written in sections 5 and 6. Where the prototypes and the engine disagree, the engine wins; section 5.2 lists the known cases.

---

## 3. The engine's contract, in the IDE's terms

These are rules, not advice. Each has a negative test in a milestone.

1. **Handshake.** The first call on a connection is `rpc.hello {protocol: "1.1", client: {name: "sherpa-ide", version}}`. Refuse to continue on `-32003` and show `data.server`. Ignore result fields you do not know. (This is today's engine; the IDE talks to one engine version at a time, and Stream I re-aligns this handshake to the final engine. No compatibility across engine versions is built, 0.4 point 8.)
2. **Bindings from the engine.** Method names, parameters, flags (reads, writes, long, signs, deprecated) come from `rpc.describe`. Generate the Rust bindings from a committed snapshot of it, and fail a test when the live `rpc.describe` differs from the snapshot. Do not use the deprecated `change.*` aliases or the "advanced" `flow.<step>` methods, with two exceptions used **only to show a packet**: `flow.packet` (a read) and `flow.resultPacket` (a long write, see rule 7).
3. **The IDE never writes a file the engine owns.** That is everything under `.sherpa/`, and every IR, brief, record, approval and lock. All such changes go through a method (`ir.edit`, `ir.rename`, `ir.bump`, `flow.*`, `hand.*`, `question.close`, `finding.*`).
   - **The one exception, which is the person's act and not the IDE's:** the embedded editor saves the person's edits to native code under `generated/<target>/` (this is the hand edit that starts flow B, and the engine calls it drift until a flow or a `hand.*` act accounts for it) and under `native/<target>/` (modules and hook bodies people own). The editor never saves on its own: only on an explicit Save.
   - **How flow B takes the edit** (verified in `src/core/change/change.ts`, `src/core/backport/loop.ts`, `src/core/backport/code.ts`, `test/ide-client.test.ts`; `docs/sherpa.md` §6.4): without `worktree`, `flow.start {mode: "code"}` does **not** apply the diff; it keeps it to know the files and the IR, and the checks read the bytes on disk. So the IDE saves the edit first, then starts the flow with the diff, and the files must stay as saved until the Result. Diff paths are relative to the target's root (the pack's `root`, default `generated/<target>`). With `worktree`, the engine makes the worktree from `HEAD` and applies the diff there: offer worktree mode only when the target's generated folder has no uncommitted changes, and say why otherwise. Record this as decision 0002.
4. **Stale writes.** Every write that declares `base` sends the version the IDE last read (`workspace.state`, `ir.read`, `file.read`). On `-32001` do not retry: reload, show the person what changed (`data.base`, `data.live`), and let them redo the act.
5. **The engine orders the steps.** After any call that finishes, and on every `stage` (finished, failed, cancelled), `waiting` and `workspace` event, read `flow.status` for each flow shown. If `waiting` is null, the only machine action offered is `flow.next`. If not, the only primary action offered is `waiting.act`.
6. **Every question reaches a person as it is.** Show `waiting.questions` with all options, the default marked, and a free-text answer always possible. Never pre-select and submit a default for the person. Never drop a question.
7. **A person signs what they were shown.** Before `flow.approve`, show the packet text whose hash is `waiting.packet`: the brief's from `gate.packet`; Behavior's from `flow.packet`; the Result's from the text `flow.next` returned when it staged it (`result.text`). Send exactly that hash. The record keeps only the hash (`change.asked.packet`), not the text: when the IDE has lost the text (restart, second window), it calls `flow.resultPacket` with the `fate` and `reason` of `change.asked` (or `gate.packet` for the brief) and enables Sign only if the hash returned equals `waiting.packet`; otherwise it reads `flow.status` again.
8. **Keys never cross the wire.** The IDE sends `key` as a path on the server's machine, or nothing. It never reads a private key file, never sends key material, never sends `by`. If `capabilities.signing` is `"none"`, every signing act is disabled with the reason.
9. **Exit meanings.** `data.exit` 3: a person must act (show who and what). 4: paused and resumable (cancel, budget of a call, provider down): offer "Run again". 5: refused: show `data.rule` or `data.stop`, and do not offer the same call again unchanged. 1: failed: show the diagnostics.
10. **One write queue.** Writes run one at a time on the server. Show a queued call as queued (`rpc.cancel` answers `queued`, `running` or `done`). Reads answer at once and must never block the UI thread.
11. **Cancel.** Every long call has a Cancel that sends `rpc.cancel`. After `-32800` the flow stays at its last finished step; show that, and offer `flow.next` again.
12. **Behind.** When `flow.status` has `behind`, show the reason and offer only `flow.rebase`.
13. **Worktree.** A flow started with `worktree` lives in another folder and needs a second `sherpa serve --root <worktree>`. The IDE starts that second server and a second connection, and shows the flow from it.
14. **Generated code is not watched by the server.** `workspace` events cover `.sherpa/` only (not `cache/`, `runs/`). The IDE watches `generated/` and `native/` itself (file-system notifications) and calls `drift.check` after changes, debounced.

---

## 4. What the person sees: the model

- **Two flows, one record.** A person starts only two kinds of process: flow A and flow B. Each is a change record (`CH-n` today, a GUID after Stream S, 0.4 point 7). Nothing else in the UI is "a process".
- **One phase spine** for both: `interview → brief → g1` (A only), `diff → backport` (B only), then `ir → g2 → [freeze → generate → g3] → g4 → done`. The bracketed phases happen inside the one signed Result; `progress` events name the parts while it runs.
- **Gates in words.** The UI names gates by what they do, with the code beside it in small type: Brief review (G1), IR freeze (G2), Code check · iOS / · Android (G3), Integration check (G4), Release check (G5, status only), Toolchain check (G0, status only).
- **Three signatures at most in the common paths:** the brief, Behavior, the Result. The intent of flow B and of a typed intent is also signed.
- **People and roles.** `owner`, `port-owner:<port>`, `platform-expert:<target>`. Who may sign which act is in `docs/sherpa.md` §2.8. The IDE shows who is asked (`waiting.who`) and, from `approvers.list`, whether the configured key can do it. **Going away** (0.4, points 2 and 4): build no client-side role logic beyond showing this.

---

## 5. UX guidelines

### 5.1 Principles kept from the prototypes

1. **Hybrid shell with an Xcode-like base.** Toolbar with an activity view, navigator on the left, editor in the centre with breadcrumb and tabs, inspector on the right, bottom panel, status bar.
2. **The IR is shown as what it is: YAML.** No invented pseudo-language and nothing that looks like Swift or Kotlin. The rendering adds structure to YAML (outline, folding, element chips, jump to reference, findings in the margin); it never hides or rewrites information.
3. **Read-only is said, with the door beside it.** Every read-only surface has a strip that says why and where the change is made. Frozen IR: "Read-only: a frozen version never changes" with **Open next version…** (`ir.bump`). Generated code with no edit: "Generated by Sherpa" with **Edit to start a code flow**. The canvas: "Read-only preview · click to navigate".
4. **Four doors to change something**, always the same, shown as chips: **Ask** (a request or an intent: flow A), **Edit IR** (bump, `ir.edit`, flow A from `g2`), **Refactor** (`ir.rename`), **Edit code** (flow B).
5. **Decisions are not modal.** A person's act (answer, sign, resolve, decide) opens in a **drawer on the right, 336 px, with no dimming**: the editor narrows, and the person keeps navigating while the drawer is open. "Later" closes it; a "needs you" badge stays in the toolbar and the item stays in the inbox.
6. **The activity view says the state without being read.** One segment per gate of the selected flow or IR: dashed (not run), running, passed, failed, needs a person. A popover gives the layers of the gate and the first failing one.
7. **Who acts is always visible:** You, Machine, Owner (or the role). Machine steps show what is running (`progress.what`, `done`/`of`) and the cost so far.
8. **Wireframes are neutral paper.** The storyboard draws screens from the IR's semantic view (seven node kinds, no layout) as flat wireframes marked "not the native render". It is a map and a navigation source, never an editor.
9. **Semantic zoom:** App → Feature → Screen, with a clickable breadcrumb and a level tag.
10. **Hand-written code that stays is flagged and escalates.** A person unit is shown with its reason, owner and state. When the engine cannot renew it, the person chooses among three acts, in these words: **Keep my code**, **Accept regeneration**, **Adapt it myself** (`hand.decide keep|accept|adapt`).
11. **Nothing is taken for the person.** No default is submitted silently, no dialog auto-confirms, no destructive act lacks an explicit confirm naming its target (`drift.restore`, discard an edit).
12. **Keyboard first.** Every act has a shortcut; Go to anything (files, IR elements, flows) with fuzzy matching; `Esc` closes the drawer; focus is always visible.

### 5.2 Where the prototypes no longer fit the engine

| Prototype | Engine today | What the IDE does |
| --- | --- | --- |
| Class-like "declaration" in pseudo-Swift | The owner refused it; the IR is YAML | YAML-first view (5.1.2); Markdown view from `ir.read {view: "markdown"}` as the reading mode |
| "Sandbox" where native code is iterated, then an IR patch | Flow B with the ladder: token, platform-only, backport, seed, unit | Code editor + "Start code flow"; ladder outcome shown from `change.ladder` and `change.route` |
| IR patch approved only if major | One signed Result per flow; Behavior signed per round | Follow `waiting`; show in the Result packet what freezes and at which level |
| Rename with a preview and derived names to tick | `ir.rename {id, element, to}` applies at once; refusals in `data.rule`; no dry run | Preview built from `ir.refs` before the call; result shown from `{files, changed, prose, linked}`; derived-name ticking is a follow-up |
| Rename on a frozen IR with a major confirm | `rename/frozen` is refused; a frozen file changes only through `ir.bump` | Offer "Open next version (major)…" showing the impact report, then rename in the draft |
| "Ask sherpa" free chat | `flow.start` with `request` (new app, new feature) or `intent` (frozen feature) | One input in the status bar that asks which of the three it is, then starts the flow |
| Human-approved units, flag per generation unit | `hand.adopt --rung seed|unit`, `hand.declare`, `hand.decide`, `hand.cap`; only model-written units | Hand code screen (section 7.8) |
| Gates G0–G4 | G0–G5; policy in shadow; every probe guess goes to a person | Names of section 4; guesses arrive in `waiting.questions` |
| Editing by AI only | Direct IR edit by a person exists (`ir.edit`, recorded as theirs) | Offered as "Edit IR", behind the read-only strip of a draft |

### 5.3 Known engine states the UI must not hide

- The sample has no real signatures; signed work runs on copies with `approvers.simulate` (`docs/sherpa.md` §11.3). When `approvers.list` reports no trusted file, the IDE says so on the project's home and disables signing with that reason. It offers `approvers.simulate` **only** when the project root is not a git repository's primary working tree with a remote, behind a confirm that says it is for copies.
- A spec flow from an intent can stall with `waiting: null` when the scenario writer keeps no scenario (`docs/sherpa.md` Appendix A, suspect 1). Detect "the same step failed twice with no `waiting`" and show the engine's message with the options the person has (close the flow from a terminal is not acceptable: write the follow-up and show the message).
- `flow.decide` `close` and `park` both close the flow today. Show both, with the engine's texts.

---

## 6. Design system

Rebuild these in the chosen toolkit as a `theme` module. No hard-coded colour or size outside it.

### 6.1 Colour tokens (light, dark)

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `frame` | `#E8EBE8` | `#232624` | window chrome |
| `island` | `#F6F7F5` | `#1A1C1B` | panels |
| `canvas` | `#FFFFFF` | `#171918` | editor and canvas ground |
| `raised` | `#FFFFFF` | `#2C302E` | popovers, drawer |
| `hover` | `#EDF0ED` | `#262A28` | row hover |
| `sel` / `sel-active` | `#DFE5E1` / `#D5E2E8` | `#2F3532` / `#283A45` | selection, focused selection |
| `line` / `line-strong` | `#D6DCD7` / `#737D77` | `#303532` / `#808A85` | separators, control borders |
| `ink` / `ink-2` / `ink-3` / `disabled` | `#1A1F1C` / `#454E49` / `#5C6560` / `#A0A8A3` | `#E6EAE7` / `#B3BBB6` / `#A1AAA5` / `#646C68` | text |
| `accent` / `accent-hover` / `accent-soft` / `on-accent` | `#0A6496` / `#08547F` / `#DAE5EA` / `#FFFFFF` | `#72B8EA` / `#8CC7F0` / `#28353C` / `#0D1B24` | primary action, focus ring |
| `ok` / `ok-tint` | `#176B3F` / `#DBE6DF` | `#5FCB92` / `#25382E` | passed |
| `bad` / `bad-tint` | `#AE2F26` / `#EDDFDC` | `#F5877E` / `#3D2D2B` | failed, refused |
| `human` / `human-tint` | `#805800` / `#E8E4D8` | `#E3B651` / `#3A3524` | needs a person |
| `blocked` / `blocked-tint` | `#59635E` / `#E3E5E3` | `#AEB7B2` / `#323533` | blocked, paused |
| `not-run` | `#727C76` | `#8A948F` | not run |
| `l0`…`l4` | `#5C6560` `#725C69` `#8B4C72` `#973172` `#930F64` | `#A1AAA5` `#C4B3BD` `#D9A0C1` `#EA8ABC` `#F879BB` | ladder levels L0–L4 |
| `ios` / `android` | `#94491A` / `#5944C6` | `#E59C66` / `#AE9FF7` | target marks |

Colour never carries a state alone: each state also has a glyph (check, cross, person, pause, dashed ring, spinner) and a word.

### 6.2 Type, density, motion

- UI font **Atkinson Hyperlegible Next**, code font **Atkinson Hyperlegible Mono** (both SIL OFL; bundle them, with system fallbacks). Base 13 px on a 20 px line; code 12 px.
- Row height 28 px, padding 12 px; compact 24/8; comfortable 32/16. A setting, remembered per person.
- Icons: 16 px, 1.5 px stroke, round caps. State glyphs: 14 px.
- Motion: enter `cubic-bezier(.16,1,.3,1)`, camera moves on the canvas `cubic-bezier(.65,0,.35,1)`, exit `cubic-bezier(.5,0,.75,0)`; drawer 280 ms. Honour the system's reduced-motion setting and an in-app switch.
- Themes: light, dark, follow system. Contrast at least WCAG AA for text and for state glyphs on their tints; check it in a test over the token table.
- Accessibility: every control reachable by keyboard and exposed to the platform's accessibility API as far as the toolkit allows (a criterion of spike S1).

---

## 7. Screens

For each screen: the calls it makes and the states it must show. Build view-models in `ide-core` (no toolkit types) so every state below is tested headless.

### 7.1 Shell

Toolbar (project name, flow selector, **activity view**, "needs you" badge with a count, theme and density), navigator (tabs: Project, Flows, Structure), editor area (tabs, breadcrumb), inspector (File, Connections, Provenance), bottom panel (Findings, Problems, Output of the current call), status bar (connection state, engine and protocol version, signing key and capability, the Ask input, queued and running calls with Cancel).

Connection states: starting the engine, hello failed (protocol), engine exited (show stderr tail, offer Restart), connected. The engine package is private and not published (`docs/sherpa.md` §9.1), so discovery follows D6 in this order: (1) the setting (a command line, or the path of the engine's repository); (2) `node <repo>/dist/cli/main.js serve` when the IDE runs from this repository and `dist/` exists; (3) `npx tsx <repo>/src/cli/main.ts serve` from the same repository; (4) a `sherpa` on the `PATH` (present only after `npm link`). The project served (`--root`) may live outside the repository. Show which was used, and check Node ≥ 22 first.

### 7.2 Project tree

From `workspace.state`, kept current by `workspace`, `finding`, `approval` events. Nodes: briefs (with open questions), IR files grouped by kind (id, version, draft or frozen, gate marks, finding count, risk class), flows (`CH-n`, mode, entry, phase, waiting mark), generated code per target (drift marks from `drift.check`), `native/` modules, hand code records. Go to anything over all of them.

### 7.3 Flow panel

The phase spine of section 4 with the current phase lit and B's two phases shown only for B. Under it: the current step in words; `waiting` as one sentence with **one primary button** that is `waiting.act`; or "Run next step" (`flow.next`) with the name of `next`; Cancel during a long call; the three numbers (`flow.cost`, `flow.count`); the rounds, questions and ladder of the record (`flow.show`) as a collapsible history; `behind` as a banner with Rebase; `unblock` as a banner with `why` and "Try again".

Start dialogs (each maps to one `flow.start`): New app from an interview; New app from drafts; New feature (incremental interview); Intent on a frozen feature; Flow from an IR edit; Code flow (target, the diff the editor built, optional intent, branch or worktree).

For a neutral flow B, when `flow.status.next` is the Result packet, ask the fate **before** calling `flow.next`: keep on this platform only (reason neutral or platform quirk), or set aside. After the packet is staged the fate cannot change without a new packet; say so.

### 7.4 Questions and approvals inbox

One list across flows and `inbox.list`, grouped by who answers. A question card: who asks (`by`), the text, `about` as links into the IR, options as buttons with the default marked, a free answer, the due date and delegation state. The act depends on `waiting.act`: `flow.answer`, `flow.resolve` (three fixed answers: the code is right, the intent is right, only on this platform; default "the intent is right"), `question.close {brief: waiting.subject, question, answer?, convention?}` (for brief questions an optional **text field** "Also record as a team convention": `convention` is the convention's text, not a flag), `flow.decide`.

A packet card: the packet text rendered as Markdown exactly as returned, its hash in short form, what the signature will do (for a Result: the list of freezes, regenerations and approvals from the packet), the key that will sign (the engine refuses if it cannot; no client-side role check, 0.4), **Sign** and **Later**. Sign is disabled until the text has been scrolled to its end.

### 7.5 IR view

- **Read:** `ir.read {id}` (YAML) and `{view: "markdown"}`. YAML with outline (the Structure tab), folding, element chips, version switcher over `frozenVersions`, findings in the margin (`finding.list`), `ir.refs` on any element (Find usages), `ir.graph` rendered as a graph, vectors and expected views on demand (`ir.vectors`, `ir.views`).
- **Edit a draft** (*superseded by 0.4 point 9: not offered in the UI*): the person edits the YAML of **one element** in a side buffer; the IDE turns the change into `ir.edit` operations `{file, op: replace|add|remove, at, yaml}` and sends them with `base`. It shows `applied`, `refused` and `diagnostics`. The IDE never writes the file. Run `ir.check` after each applied edit and show the diagnostics.
- **Frozen file** (*bump superseded by 0.4 point 9*): read-only strip; "Open next version…" asks the level (patch, minor, major, each explained in one line), calls `ir.bump`, shows the impact report.
- **Rename:** preview from `ir.refs`, then `ir.rename`; each refusal rule (`rename/frozen`, `collision`, `ambiguous`, `frozen-dependent`, `not-element`, `name`, `breaks`) has its own message and next act.
- **After edits:** "Start a flow from this edit" (`flow.start {mode: "spec", ir}`).
- Findings: `finding.answer` and `finding.decide` (signed) from the margin and the bottom panel.

### 7.6 Code view, editor and diff

- Read any project file with `file.read`. Generated files show their header data (IR, unit, pack) and the lock entry (writer, model, state) in the inspector's Provenance tab; "Open the IR element" jumps to the element that the unit reads.
- **Editor:** syntax highlighting for Swift, Kotlin, YAML, JSON, Markdown, Gradle Kotlin script; find and replace; multi-cursor is optional. Editing a generated file first shows what will happen (the file becomes drift; a code flow or a hand-code act must account for it), then unlocks it. Template- and data-written units and every test file are shown as not editable by hand, with the reason: only model-written units that are not tests can be a person's (`src/core/hand/hand.ts`, `adoptable`), and a template, data or test change goes through the IR or the pack. Before enforcing the same rule for flow B, check in `src/core/backport/` whether a code flow refuses an edit of a template unit; if it does not, allow the edit and let the engine's answer stand.
- **Diff:** the person's edit against the engine's bytes, per file and for the whole target, as a unified diff with paths relative to the target's root. The engine does not serve the bytes it wrote (the lock has only their hash), and `HEAD` differs from them after an uncommitted `generate`. So the IDE takes a **snapshot of the file when the person unlocks it** (and checks that its body hash, header excluded, matches the lock's `content`, else it is already drift and the IDE says so); the diff is against that snapshot. Snapshots live in the IDE's data folder, not in the project.
- **From a diff:** Start code flow (7.3); Declare as in progress (`hand.declare`); Discard my edit (`drift.restore`, with a confirm naming the files).
- Code intelligence as far as spike S2 allows (section 8.2).

### 7.7 Storyboard canvas

Read-only, three zoom levels (5.1.9). Sources: the composition (features, entry, how features are reached), each feature (screens, states, navigation, semantic view), `ir.views` (the expected tree per scenario, for screen states), `ir.graph`. The IDE computes the layout (layered graph per feature; orthogonal routing; aggregate parallel links as "3 links"). Positions the person adjusts are stored **outside the project** (the IDE's own data folder, keyed by project root and IR id), because the IDE writes no project file; a project-level sidecar is a follow-up. Click a screen or a link: reveal the element in the IR view and open Connections. Filters by feature; minimap; fit. Must stay usable with 10 features and 50 screens (criterion in I7).

### 7.8 Hand code and drift

`hand.list` and `drift.check`. A table per target: file, unit, state (`person`, `needs-revalidation`, `in-change`, `stale`, `edited`), rung (seed, unit), reason, owner, the count against `limits.personUnits`. Acts: Adopt (`hand.adopt`, rung, reason from the allowed list, owner; `ir-gap` is refused by the engine: say that this case is a code flow), Declare, Decide on an escalation (the three words of 5.1.10, with the proposal's diff beside the person's code), Accept more than the cap (`hand.cap`), Restore (`drift.restore`).

### 7.9 Settings

Engine and Node paths, signing key path (never its content; recommend a key held by `ssh-agent` with confirmation), theme, density, motion, events console on or off. Stored in the IDE's own config folder per person, never in the project.

---

## 8. Architecture

### 8.1 Workspace layout

```
ide/
  Cargo.toml                    # workspace; pinned toolchain in rust-toolchain.toml
  crates/
    sherpa-protocol/            # types generated from the rpc.describe snapshot; errors; events
    sherpa-client/              # transports (stdio child, WebSocket), hello, call ids, cancel, event stream
    ide-core/                   # project model, flow driver, view-models, commands; no toolkit types
    ide-editor/                 # text buffer, highlighting, diff; language-server client if S2 passes
    ide-canvas/                 # storyboard model and layout; drawing behind a trait
    ide-ui/                     # the toolkit: windows, widgets, theme
    ide-app/                    # binary `sherpa-ide`
  xtask/                        # regenerate bindings, record fixtures, package
  fixtures/                     # rpc.describe snapshot, recorded sessions
docs/ide/
  plan.md  followups.md  decisions/  reports/
```

- `ide-core` is the product; `ide-ui` is a thin layer. Everything of sections 3 and 7 that is a rule or a state lives in `ide-core` and is tested without a window, against a real `sherpa serve`.
- Async runtime in the client and core; the UI thread never waits on the engine. State changes reach the UI as messages.
- A `FakeEngine` (scripted JSON-RPC peer) for negative tests the real engine cannot be made to produce on demand.
- Dependencies: few, pinned, with licences compatible with MIT (`cargo deny` in CI). No network at run time except what the engine does.
- **Lightweight budget** (release build, macOS on Apple silicon; Linux and Windows are follow-ups, 0.4): binary at most 40 MB; cold start to an interactive window at most 1 s without the engine, 3 s with the tree shown on the sample; idle memory at most 200 MB with the sample open; idle CPU near zero (no polling loop: events and file notifications). Measure in I9; a miss is a stop.

### 8.2 Spikes

**S1, the toolkit.** Compare at least two pure-Rust toolkits on the same three probes, on all three platforms. Candidates to consider: GPUI, Iced, Slint, egui (check the current state and licence of each first; Slint's licence in particular). Probes: (a) a code editor showing a 5,000-line Swift file with highlighting, smooth scrolling and IME input; (b) the shell of 7.1 with the tokens of section 6, a tree of 2,000 rows, the drawer animation; (c) the canvas with 50 wireframes, pan and zoom at 60 fps. Criteria, in order: all three platforms work; text editing quality (IME, selection, clipboard, undo); accessibility API exposure; performance and the budget of 8.1; maturity and API stability; licence. Output: `docs/ide/reports/S1.md` with measurements and decision 0001. **Stop for the owner** with the recommendation.

**S2, code intelligence.** Explore completion, hover, go to definition and diagnostics in the embedded editor through the Language Server Protocol. Check: `sourcekit-lsp` on the generated Swift package and Xcode project (macOS; and what resolves on Linux and Windows, where there is no iOS SDK); a Kotlin language server on the generated Gradle modules (which servers exist today, their state, start-up time, memory, whether they need a Gradle sync). Measure: time to first completion, memory of each server, correctness on the sample's generated code and on `native/` modules. Outcome is one of: adopt for both languages; adopt for one; highlight-only with "Open in Xcode / Android Studio" as the fallback. The servers are found on the machine, never bundled. Output: `docs/ide/reports/S2.md` and a decision. S2 does not block I1–I5; its result is built in I8.

---

## 9. Milestones

Each milestone lists: **Builds**, **Proves** (acceptance, checked by tests unless marked manual), **Negative tests**, **Needs from the owner**. All tests run with recorded model answers on a temporary copy of `examples/notes` prepared with `approvers.simulate`, unless stated.

### I0. Ground and spikes

- **Builds:** `ide/` workspace skeleton, a CI workflow of its own, macOS only (0.4; it said three platforms) (build, test, `clippy -D warnings`, `fmt`, `cargo deny`) triggered by pushes to `ide/**` branches, pull requests that touch `ide/`, and manual runs (`workflow_dispatch`), so the engine's pushes spend no macOS or Windows minutes; the test harness that copies the sample and starts `sherpa serve`; spikes S1 and S2 (S2 may finish later).
- **Proves** (Linux and Windows parts deferred, 0.4)**:** `sherpa serve` starts and answers `rpc.hello` on Linux (the engine's CI already runs there) and on Windows (never tried: `ssh-keygen -Y` and `git` must be on the `PATH`), or the report says exactly what fails (an engine follow-up, not yours to fix; if the engine cannot run on a platform, the IDE on that platform is built and tested against `FakeEngine` only, and the report says so). S1 report with measurements.
- **Needs:** the owner's choice of toolkit. **Stop.**

### I1. Protocol and client

- **Builds:** `sherpa-protocol` from the `rpc.describe` snapshot; `sherpa-client` over stdio and WebSocket (token file); hello, calls, batch not required, events with per-connection filter, cancel, error mapping with `data.exit`.
- **Proves:** a headless Rust port of `scripts/ide-client.ts` drives flow B on the sample copy from a hand edit to `done`, every signature over the server; the binding test fails when the snapshot is stale; reads answer while a long write runs.
- **Negative tests:** call before hello (`-32002`); wrong protocol (`-32003`, as today's engine answers it); unknown parameter (`-32602`); `key` holding key material is refused before sending by the client itself; stale `base` (`-32001`) surfaces both versions; cancel of a queued and of a running call; engine process killed mid-call (the client reports, restarts on request, no hang); a 16 MiB frame limit respected; a non-loopback WebSocket reports `signing: none` and the client refuses to send signing acts.
- May continue to I2 without stopping if all checks pass.

### I2. Shell and project tree

- **Builds:** `ide-core` project model from `workspace.state` and events; file watching of `generated/` and `native/`; `ide-ui` shell (7.1), tree (7.2), theme (section 6), settings (7.9), engine discovery, Go to anything.
- **Proves:** a change made by the CLI in a terminal appears in the tree within the watch interval (`workspace` with `by: outside`); a hand edit of a generated file shows a drift mark; theme and density switch live; token contrast test passes; every control of the shell reachable by keyboard (manual check listed in the report).
- **Negative tests:** project with no `.sherpa/`; engine not found (clear instructions, no crash); engine exits; approvers file missing (signing disabled with the reason).

### I3. Flows, inbox, packets, signing (flow A)

- **Builds:** the flow driver in `ide-core` (the loop of `docs/sherpa.md` §6.2, exactly); flow panel (7.3); inbox (7.4); the drawer; activity view.
- **Proves:** from the UI's view-models, headless: a new app from an interview to `done` (two signatures); a typed intent on the frozen feature to `done` (intent, Behavior, Result); a new feature by incremental interview; the three numbers shown match `flow.cost`. Manual: the same three in the window.
- **Negative tests:** Sign with a hash that is not `waiting.packet` is impossible from the UI and refused if forced; a second window answers first (the first gets `-32001` or a changed `flow.status` and reloads without losing the person's typed text); budget stop (exit 3 with `waiting`); pause (exit 4) offers Run again; refusal (exit 5) does not; `behind` offers only Rebase; a flow stuck with no `waiting` after two identical failures shows the stall banner (5.3); no default is ever sent without a click (assert on the call log).
- **Stop** for the owner: this is the first usable product.

### I4. IR view and edit

- **Builds:** 7.5 in full.
- **Proves:** an element edit becomes `ir.edit` operations and the draft still passes `ir.replay`; the IDE process wrote no file under the project (assert by file-system audit in the test); bump shows the impact report; rename applies and lists what changed; direct-edit flow from `g2` to `done` with one signature.
- **Negative tests:** edit of a frozen file is not offered and `ir.edit` on it surfaces the refusal; each `rename/*` rule shows its own message; an edit refused by the schema leaves the buffer intact with diagnostics; stale `base` on `ir.edit`.

### I5. Code editor, diff, flow B

- **Builds:** `ide-editor` (buffer, highlighting, save, diff), 7.6, the code-flow start dialog, reader questions, intent (with the engine's `intent/copied` refusal explained), divergences, exception packet, fate choice for a neutral edit, branch and worktree modes (second server).
- **Proves:** in the window model, headless: a hand edit to a model-written unit of the sample → Start code flow → `done`, both targets regenerated; a token-value edit takes the token route (no Behavior); a neutral edit kept as platform-only; a worktree flow driven through the second connection.
- **Negative tests:** edit of a template-written unit or a test follows the verified rule; the edit is on disk before `flow.start` (assert); worktree mode refused with a reason when the target has uncommitted changes; the diff sent equals the diff shown (byte compare); Discard restores the engine's bytes; the exception packet path (`flow.decide`) with each choice; editor crash-safety (unsaved buffer recovered after a kill).
- **Stop** for the owner.

### I6. Hand code and drift

- **Builds:** 7.8.
- **Proves:** adopt as seed and as unit on the sample copy; an escalation produced by changing the contract shows the three acts and each does what the engine says; the cap blocks and `hand.cap` lifts it.
- **Negative tests:** adopt of a template unit refused; reason `ir-gap` refused with the pointer to a code flow; third Keep refused.

### I7. Storyboard canvas

- **Builds:** `ide-canvas` and 7.7.
- **Proves:** the sample renders at the three zoom levels; a synthetic project of 10 features and 50 screens (fixture built with engine operations or, if that is not feasible without models, fed through `FakeEngine`) lays out with no overlapping nodes and pans at 60 fps on the reference machine; click-to-reveal lands on the right IR element.
- **Negative tests:** a feature with no screens; a composition with a missing feature; an IR the engine reports as failing `ir.check` still draws what it can and says what it cannot.
- Write the follow-ups for every datum the canvas had to derive by parsing YAML that a projection method should give.

### I8. Code intelligence (only what S2 adopted)

- **Builds:** the language-server client and its UI (completion, hover, diagnostics, go to definition), server discovery and lifecycle.
- **Proves:** the measurements of S2 hold in the product; a missing server degrades to highlight-only with one line saying why.

### I9. Hardening and packaging

- **Builds:** packages for the three platforms (signed where the owner provides identities; otherwise unsigned with instructions), crash and log files in the IDE's data folder, the performance budget tests of 8.1, the accessibility pass, `ide/README.md` (install, run, how it finds the engine), an update of `docs/ide/followups.md` sorted by what blocks users most.
- **Proves:** the budgets; a full pass of both flows by hand on each platform (the iOS target only on macOS), listed step by step in the report.
- **Final stop.**

---

## 10. Testing

- **Headless first.** Every rule of section 3 and every state of section 7 has a test in `ide-core` against a real `sherpa serve` on a sample copy with `SHERPA_RECORDING`; `FakeEngine` only for what the real engine cannot produce on demand.
- **Recorded sessions.** `xtask record` stores the JSON-RPC traffic of each proving scenario under `ide/fixtures/`; replaying them is the fast suite. The live suite (real server, recorded models) runs in CI on macOS and wherever I0 found the engine runs.
- **File-write audit.** A test helper snapshots the project tree before and after each scenario and fails if the IDE process wrote any file outside the allowed set (3.3).
- **Call-log assertions.** Tests assert on the exact sequence of methods sent (no advanced `flow.<step>`, no `change.*`, no call that takes a default for a person).
- **UI tests** as far as the chosen toolkit allows (state snapshot or screenshot tests of the shell, drawer, packet card in both themes).
- No test may call a real model or need a real key.

---

## 11. Follow-ups for the engine

`docs/ide/followups.md` has one entry per gap:

```
### F-nn: <title>
- Kind: missing method | missing field | missing event | behaviour | document
- Found in: <milestone>, <screen>
- What the IDE needs, in one paragraph
- What the IDE does today instead (the stated degradation)
- Proposed change (method name, parameters, result), as a suggestion
- Re-alignment: what changes in the IDE once the engine has it (files, tests)
```

Candidates already visible; verify each against the code before writing it:

1. No `flow` event: the IDE re-reads `flow.status` after other events.
1b. The text of a staged packet is not kept in the record (`change.asked.packet` is the hash): the IDE re-stages with `flow.resultPacket` after a restart.
2. `ir.rename` has no dry run, and no way to choose derived names.
3. No type or structure projection of an IR (elements with kinds, members, references in one call): the IDE parses YAML for the outline and the storyboard.
4. No place in the project for storyboard positions.
5. The engine's bytes of an edited generated file are not served by a method (the diff base): the IDE snapshots on unlock.
6. Generated code is not in `workspace` events.
7. The reserved `change` parameter: a second server per worktree until then.
8. Real keys and a "solo" mode are open in `docs/followups.md`: until then signing works only where an approvers file exists. The target makes signatures optional (0.4).
9. The stalled spec flow (Appendix A, suspect 1); `park` equal to `close`.
10. Whether the engine runs on Windows and Linux: deferred with those platforms (0.4); `docs/followup/plan.md` §5.8.
11. `policy.show` is flagged as a write though it reads (`src/server/rpc.ts`: no `reads: true`), so it waits in the write queue (`docs/sherpa.md` Appendix A, 30).
12. The `diff` parameter of `flow.start` does not say, in `rpc.describe`, that the edit must already be on disk and that paths are relative to the target's root (documented only in `docs/sherpa.md` §6.4 and `docs/ide-guide.md`).
13. The engine's package is private: no installable `sherpa` command for an IDE user who does not clone the repository.

---

## 12. Done

v1 is done when: I0–I9 have their reports with every acceptance check green or explicitly waived by the owner; both flows run from the window on macOS against the sample copy (Linux and Windows are follow-ups, 0.4); the file-write audit and the call-log assertions pass; the budget of 8.1 holds; `docs/ide/followups.md` lists every gap with its re-alignment note; nothing outside `ide/`, `docs/ide/` and the IDE's CI workflows has changed.
