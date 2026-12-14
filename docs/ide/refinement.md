# IDE refinement plan

**For:** the reviewer at the end of the implementation (after I9). **Kept since:** 2026-12-14, at the owner's request
("any gap is to be placed in a follow-up IDE refinement plan that is to be fed to a reviewer at the end of the
implementation"). Each milestone adds its gaps here instead of stopping for answers. In the meantime the recommended
option is taken and named.

Engine-side needs stay in `followups.md` (F-nn). This file holds what the **IDE** left undone, unverified or decided
provisionally, and the questions for the owner. Each entry says where it came from, what was done meanwhile, and what the
reviewer should decide or check.

Kinds: **Q** a question for the owner · **G** a gap (built partly or not at all) · **V** built but not verified the way the
plan asks · **P** polish.

## Questions for the owner

| # | From | Question | Meanwhile |
| --- | --- | --- | --- |
| Q-1 | I4 | IR view: offer **Add item** and **Remove** in the side buffer (the core already builds `add` and `remove` operations), or only edit an existing element? | Only edit (`replace`) is offered |
| Q-2 | I5 | Worktree flow: the saved edit stays in the main folder after the flow moves to the worktree. Offer to discard it there right after the start? | Left to the person |
| Q-3 | I5 | Worktree flow: a second window with its own engine (decision 0008), or show the flow inside the same window? | Second window |
| Q-4 | I5 | Discard, when the engine cannot restore a file (F-08): keep putting back the IDE's snapshot, or refuse and point to `git checkout`? | The snapshot is put back, named in the confirm |
| Q-5 | I6 | Restore on the hand-code table goes through I5's Discard, which covers **every** edited file of the target (F-08 has no per-path restore). Acceptable until F-08, or hide Restore when the target has more than one edited file? | Restore opens Discard, which names every file before writing |
| Q-6 | I7 | Storyboard: plan 7.7 says a click reveals the element in the IR view. A click now selects (connections shown beside the canvas, with **Reveal in IR view**) and a double click goes down a level (decision 0009). Keep, or reveal on click? | Select on click |
| Q-7 | I7 | Storyboard positions: keep them personal (IDE data folder) or ask the engine for a project-level place (F-24)? | Personal |
| Q-9 | I9 | **The start-up budget (plan 8.1) was missed, and a miss is a stop.** The tree with the sample is drawn 3.14–3.37 s after start on a first open (limit 3 s), 2.14–2.28 s when reopened. The IDE's own part is 0.2–0.3 s; the rest is the engine's start and first reads (F-25). Waive the first-open figure until F-25, change the budget to "reopened", or hold v1 until the engine is faster? | Reported as missed; nothing waived |
| Q-10 | I9 | Distribution: give a "Developer ID Application" identity (and a bundle identifier in place of the placeholder `local.sherpa.ide`) to sign and notarize the app, or keep ad-hoc builds for people who build it themselves? | Ad hoc; `SHERPA_IDE_SIGN_IDENTITY` signs when given |
| Q-11 | I9 | The engine idles at 10–14 % CPU because the IDE starts it with `--watch 2` (F-05). Raise the default interval (outside changes then arrive later), or have the IDE watch `.sherpa/` itself and drop `--watch`? | `--watch 2`, as since I2 |
| Q-8 | S2 | Kotlin code intelligence: JetBrains `kotlin-lsp` is alpha and cannot read Android resources, so it was not installed or measured (decision 0010). Install it on this machine to measure with `ide/spikes/s2-lsp/probe.py`, or keep Kotlin highlight-only until it leaves alpha? | Highlight-only, with Open in Android Studio |

## Gaps and checks, by milestone

### I2–I4 (carried)

- **P** Keyboard: drawer and view buttons are clickable but not in a tab order; Esc closes drawers (I2, I3, I4).
- **G** I3's client-side role check in the packet drawer still stands, against plan 0.4 point 2 (no client-side role checks).
- **P** IR view: a jump to an element lands about 17 lines too high while the side buffer is open (I4).
- **P** IR view: findings in the margin are coloured bands, not glyphs; the list under the YAML says them in words (I4).
- **V** `finding.answer` and `finding.decide` were never sent to the real engine; only the local refusal is tested (I4).
- **V** Window acts of I4 checked headless, not by clicking; the steps are in `reports/I4.md`.

### I5

- **V** Flow B paths to `done` (backport, two signatures, neutral fate, exception packet, `intent/copied`) are proven on
  scripts only; live, the flow stops at the diff reader or at the iOS build (F-10).
- **V** The fate picker, the exception packet and the neutral intent were never shown in the window (no engine state
  reaches them on the sample).
- **V** The worktree window was never opened in the window; the second connection is proven headless.
- **G** After an absorbed Result, the snapshot of a file is not refreshed: the next unlock keeps the old engine bytes.
- **G** The inspector shows "Nothing selected" when a file is opened by link; Provenance lacks the IR element (F-21).
- **G** Tests are refused only once the engine marks them (F-20); today a template or data unit gets a warning.
- **G** Multi-cursor (optional in 7.6) is not offered.
- **G** No guard against starting a second flow on the same target while flow B is open (plan 0.5 C-2): the engine's
  answer stands.

### I6

- **V** Adopt as seed and as unit, the three escalation acts, the third Keep and the cap/`hand.cap` are proven on scripts
  only: live, `hand.adopt` stops at the code's build (F-10), so no escalation or over-cap state can be produced on the
  sample. Live: the table, the template refusal, `ir-gap`, a unit with no reason, `hand.cap` within the cap.
- **V** The Decide and Cap drawers were never shown in the window (no such state on the sample); the Adopt drawer was.
- **G** The cap is the engine's default (2), not the project's `limits.personUnits`, and a cap accepted in an earlier
  session shows as over until G4 is read (F-22).
- **G** A seed's cold generation runs inside `hand.adopt`; the IDE shows no progress for it beyond "a call is running".
- **P** The table's header columns sit a little off the data columns when the acts cell is wide; long unit names are clipped.
- **P** The tree's "Hand code" section counts records only; drift is counted on each target's row.

### I7

- **V** The click-through (select, double-click down, drag a screen, Reveal in IR view, filter, Reset layout) was checked
  headless through `ide-canvas` and `ide-core`, and the levels by screenshots; not by clicking in the window.
- **V** 60 fps measured on this machine only (M-series, 120 Hz display): the bench pans for six seconds; every wireframe
  of the 50-screen synthetic project in view holds 119 fps (mean 8.4 ms, p95 8.6 ms). Not measured on a 60 Hz display or
  older hardware.
- **G** The inspector's **Connections** tab stays empty: the canvas's side panel says a selection's connections instead.
- **G** The app level routes links between features straight across clusters when they change rows (seen with 10
  features); the minimap can cover part of the canvas in a narrow window.
- **G** A screen with more view nodes than fit shows "…" and no count; the Screen level draws the same wireframe larger,
  not one per state.
- **G** The canvas reads the IR's YAML (F-23); the composition's `alias.Entry` references are split on the first dot.
- **P** Keyboard: the canvas has no keyboard pan, zoom or selection.
- **P** A test of I1, `sherpa-client` `cancel_of_a_running_and_of_a_queued_call`, fails about one run in three under load:
  the recorded G1 can end before the cancel arrives. Seen in I7; not changed.

### S2 and I8

- **V** In the window, the completion menu, the hover popover and Go to definition (including the jump into another
  project file on its line) were not clicked or typed: the screenshots show the health line, the counts and the
  diagnostics underline. The client behind them is proven live (`ide-editor/tests/lsp_live.rs`), and the editor's hooks
  are the component's own.
- **V** Kotlin was not measured (Q-8): no Kotlin server is on this machine.
- **G** "Preparing the package" depends on the server's progress reports: a file attached before the first report shows
  the ready line for a few seconds while the server still builds (seen at 4 s on a cold package).
- **G** The Xcode project's own files (`generated/ios/App/`) get partial answers: no build server (`xcode-build-server`)
  is in scope. The line says so.
- **G** A definition outside the project (the SDK's interfaces) is named in a notice, not shown.
- **G** The engine on another machine (`REMOTE`) is handled in `ide-editor` only: the window always runs its engine
  locally today, so it never shows that line.
- **G** The language server's memory is outside the IDE's 200 MB budget (plan 8.1): it peaks above 1 GB while it builds
  a package (its compiler processes) and settles near 70 MB. I9's measurement should say which process it counts.
- **G** The restart limit counts per package and per window; there is no way to start a stopped server again but
  reopening the window.
- **P** The whole text is sent on every change (fine for files of this size); no code actions, rename or signature help
  (not in the plan).
- **P** Open in Xcode opens the single file, not its package or project.

### I9

- **V** The budget miss of Q-9. The other budgets hold on 3 runs (`reports/I9/budget.json`): binary 31.6 MB (40), window
  without the engine 0.29 s at worst (1 s), idle memory of the IDE 105 MB (200), idle CPU 0.05 % (1 %), nothing left
  running after quit. "Cold" is the first launch after a build: the system's file cache cannot be emptied without
  administrator rights. The engine (~190 MB) and the Swift server (I8) are separate processes, measured and not counted.
- **V** Plan I9 asks for a full pass of both flows **by hand**. The owner chose screenshots only (I3); the steps are
  listed in `reports/I9.md` for the owner to run. Live, both flows still stop where the platform tools are needed (F-10).
- **V** Accessibility: the window's macOS accessibility tree was read through System Events (buttons, tabs, the tree's
  rows, text fields, with their names). VoiceOver was not run by hand, and Tab, Enter and Space were not pressed in the
  window (the owner's choice: no driving the window); they rely on GPUI's own handling of focusable elements.
- **G** Rows made pressable in I9 (findings, diagnostics, levels, usages, the storyboard's filters and crumbs, the hand
  table's files, the status bar's Cancel, the search hits) have a role but no label of their own; buttons, tabs and tree
  rows are named. Disabled buttons are plain text, not exposed as disabled buttons.
- **G** Linux and Windows packages are not built (plan 0.4).
- **G** No app icon; a folder dropped on the Dock icon, or `open -a "Sherpa IDE" <folder>`, is not opened (macOS sends it
  as an open-files event, which GPUI hands over without the app; `--args <folder>` works).
- **G** The login shell is asked interactively (`-i -l`) so Node from `.zshrc` is found; a shell whose start-up prompts
  or prints to the terminal costs up to 3 s before the engine starts, then the IDE's own `PATH` is used.
- **G** A crash of the engine is in the log (its last error lines), not a crash report of its own.
- **P** A log grows for the whole launch; only the number of logs is bounded (10).

### I10

- **V** Review and the approval drawer were restyled with the shared components but not captured: on the sample every flow
  stops before a packet (a model answer missing from the recording, or Xcode, F-10). Capture them once F-10 lands.
- **V** Budgets after I10 (owner: do not rely on them, the IDE will change): first-open tree still over 3 s (Q-9), one run
  of nine with idle CPU at 1.65 % (not reproduced, cause not looked for), window without the engine up to 415 ms, memory
  +5 MB (fonts).
- **G** Copy as CLI is not yet on the approval drawer, the hand-code decisions or the flow's next step.
- **G** The prototype's inspector (identity, IR source, per-gate status) is richer than the IDE's (file facts; Connections
  empty until F-21).
- **G** The prototype keeps an act row in the status bar (Ask sherpa, Refactor, YAML, Propose change…, Change); the IDE has
  one primary action in the title bar and acts on their views. Decide which the product keeps.
- **G** The tree groups IR by kind (the engine's grouping); the prototype groups by namespace folders.
- **G** I9's logs and crash reports still say "Sherpa IDE", and the data folder is `Application Support/Sherpa IDE`
  (kept so settings are not lost). Rename with a migration if the lowercase name must be everywhere.
- **G** The flow's own page repeats the stage spine that the pipeline bar now shows; one of the two could go.
- **G** The rail uses the icons GPUI's kit embeds (folder, refresh, user, map…): no folder-tree, pull-request, hand or lock
  icon; the lock is the ▣ character.
- **P** `SHERPA_IDE_WINDOW` and `--open settings` exist for captures; keep or hide them.

## How to use this file at review

1. Answer the questions; each answer becomes a decision (`decisions/NNNN`) or a change.
2. For each **V**, run the check the plan asks (live or in the window) once the engine's follow-ups land (F-10 first).
3. For each **G** and **P**, decide: build, defer with a reason, or drop.
