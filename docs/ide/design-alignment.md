# sherpa IDE: design alignment brief (owner's prototype guidance)

**Status:** 2026-12-14. **Owner:** William (mobliam). **For:** the session building the IDE on `ide/main` (milestones I0–I9 done; I9 stopped on the budget question Q-9).

**Why this file exists.** The IDE works, but it looks and reads much less like the owner's prototype than intended. That is a gap in `docs/ide/plan.md`, not in the code: the plan said the prototypes were not in the repository and kept from them only colours, fonts, density and a few principles (sections 5 and 6). No layout, no components and no visual acceptance criteria were given. This file adds what was missing. It gathers the owner's directions given while the prototype was built (10–14 December), and the layout and components of the last prototype, all restated for **sherpa as it is today**.

**The prototype is in the repository:** `docs/ide/design/prototype/prototype_ide_sherpa.html` (the owner's last version, "sherpa IDE · Change (flusso bilaterale)", 11 December). Open it in a browser:
- the bar at the top is prototype-only (OS, simulations, demos, test path, "Perché così");
- `#demo` plays the end-to-end hybrid demo (new project to four features);
- `#demo-change` plays the Change demo (both flows through one object);
- "Perché così" lists the owner's decisions round by round.

It is the visual reference of section 6. It is untracked on `ide/main` when you start: commit it in I10, as it is (`.DS_Store` is already ignored).

---

## 0. Scope and rules

1. **Presentation only; do not touch the logic.**
   - Change `ide-ui` (views, layout, components, theme) and, where a view needs it, add **read-only display fields** to the view-models in `ide-core`.
   - Do not change, in `ide-core` and `sherpa-client`: the flow driver; the calls, parameters, order or timing of calls; what is sent to the engine; the write queue; the file-write rules.
   - The call-log assertions and the file-write audit of I1–I9 must still pass unchanged.
   - If a visual needs data the protocol does not give, show what exists and write a follow-up (plan section 11). Never read engine files to get it.
2. **sherpa's shape wins.** Where the prototype shows something the engine does not have, or that the owner's decisions of 14 December remove (plan §0.4), follow section 4 of this file. Plan §0.4 and §0.5 still apply in full.
3. **Work as a milestone: I10 "Design alignment", after I9.** I9 measured the budget, accessibility and packaging on the old interface, so I10 ends by **running I9's checks again** on the new one: `cargo xtask package`, `cargo xtask budget 3`, the accessibility-tree reading. Report the deltas.
   - The first-open budget miss (3.14–3.37 s against 3 s, Q-9) is still the owner's open question. Most of that time is the engine; the IDE's own share is about 0.3 s. I10 must not make it worse.
   - Same rules as the other milestones: one commit per coherent step, a report at `docs/ide/reports/I10.md`, then **stop for the owner**.
4. **Keep what I9 added.**
   - **Accessibility:** every button, tab, choice and clickable row stays a Tab stop with a role and a VoiceOver name. Tree rows keep arrow navigation, the tree-item role and their names. A control that moves (theme, density) keeps its name in its new place.
   - **Start-up and diagnostics:** the start-up order (state first, then `drift.check`), the crash banner, the logs, the login-shell `PATH` and the last-project opening are logic: do not change them.
   - **Naming, in presentation only:** the name is lowercase everywhere a person sees it. Use "sherpa IDE" for the app bundle name and display name (`CFBundleName`, `CFBundleDisplayName`, `sherpa IDE.app` in `xtask package`), the window title ("sherpa IDE — <project name>", not the folder path) and the crash banner ("sherpa IDE stopped unexpectedly…"). The bundle identifier stays as Q-10 decides.
   - **App icon:** `xtask package` adds the `.icns` derived from the logo (section 1, point 7) and `CFBundleIconFile`.
4. **Acceptance is visual and measured.** See section 6.

---

## 1. The owner's directions (what he asked for, in substance)

Each line is a direction the owner gave during the prototype work, followed by what it means for the IDE today.

1. **Users are developers and tech leads, with no difference between them.** Everybody uses the IDE the same way. Anyone can do any act, including approving their own work; source control (branch protection, PR review) decides what reaches official branches.
   → No role switch, no "waiting for the tech lead", no "ask X to approve". Same views, same buttons for everyone (plan §0.4).
2. **Familiar to object-oriented developers: a hybrid of Xcode and JetBrains Rider.**
   - The base is Xcode-like: a storyboard/canvas of the app, navigator on the left, inspector on the right.
   - Navigation and refactoring are Rider-like: namespace tree, Go to Type, Find Usages, Rename with preview, quick-fix.
   - **Rename and quick-fix are spec flows** (owner, 14 December). The Rider-style preview stays: references, derived names to tick, impact. The act becomes **Propose this rename…** / **Propose this fix…** (the lightbulb), which opens the existing spec-flow start dialog prefilled with the intent. The direct `ir.rename` call leaves the UI. Go to Type and Find Usages are reads and stay as they are.
   - IR files are shown **like class files in a namespace folder tree**.
3. **YAML-first, and never edited by a person.** The IR is shown as what it is: schema-aware YAML, always read-only. An IR change is only the result of one of the two flows (spec or code); the doors are Propose change… and Edit the code. No pseudo-Swift or class-like declaration, no other language. The rendering adds structure (outline, folding, element chips, jump to reference, findings in the margin) and never hides or rewrites information.
4. **A product-oriented storyboard of the app.**
   - The app's screens and navigation flow, at low detail, drawn as neutral draft wireframes marked "not the native render".
   - Read-only, with a strip that says so and where changes are made.
   - Three zoom levels: **App → Feature → Screen**. At Screen level the view is a **split: YAML on the left, the read-only canvas on the right**. A click on the canvas reveals the YAML key and opens Connections.
5. **Native code is edited inside the IDE, beside the IR**, not in Xcode or Android Studio.
   - Code that stays hand-written (native modules, ports) is consult-only in the IDE, with a quick **Open in Xcode / Android Studio** button in the file header.
6. **Decisions are not modal.**
   - A person's act opens in a **drawer on the right**, with no dimming: the editor narrows and the person keeps navigating.
   - **Later** closes the drawer; a **"needs you"** badge stays in the title bar and the item stays in the inbox.
7. **The name is always lowercase: sherpa.** The logo is in `docs/ide/design/logo/sherpa_logo.png`: 2048×2048 PNG with a transparent background. It shows a climber with a stick going up a mountain outline, an orange sun, and the "sherpa" wordmark under it. Colours: ink `#0F172A`, sun `#F49B09`. Derive the assets from it; they are presentation, not logic:
   - **mark only** (mountain, climber, sun, without the wordmark) for small sizes: the 18 px title-bar mark, the window and dock icon, the favicon-size uses;
   - **full logo** (with the wordmark) for About and the Welcome screen;
   - a **dark-theme variant**: ink recoloured to a light ink close to the Granite `ink` token, sun unchanged. The mark follows the theme;
   - the **macOS app icon** set (`.icns`, 16 to 1024 px) from the mark, with enough padding for the macOS icon grid.

   Generate the variants with a small script under `ide/xtask` (or commit them as files) and keep the original unchanged.
8. **Developer words on screen; sherpa's terms in tooltips.** Each renamed label has a tooltip "label · sherpa: term", and a Glossary lists label, sherpa term and meaning.
   - **Gate names:** Toolchain check (G0), Brief review (G1), IR freeze (G2), Code check · iOS / Code check · Android (G3, one per target), Integration check (G4), Release (G5); subtitle "Quality gate".
   - **Escape-hatch levels:** Core IR, Profile, Asset binding, Platform mark, Native port (L0–L4 in tooltips only).
9. **IDs are never shown alone.**
   - A record ID is a grey suffix after a short title ("Decision D-019 · Title is required"), never the label itself.
   - Hashes are a short chip "#" plus 8 characters, with the tooltip "content hash".
   - Costs are shown to the cent.
10. **The approved readability plan** (the 15 shared rules, main ones):
    - **one status vocabulary** with the same glyph everywhere: Passed, Stopped at …, Your review / Waiting for …, Running, Next: …, Not run;
    - **one attention count**, "N need you", shown the same in the title bar, inbox, rail and status bar;
    - a **pipeline bar** with gates as stations and their names beside them;
    - **one gate card** for every gate: state → one box with the cause and the single act that resolves it → the checks, quiet → a footer with the act, its condition in words, and labelled facts;
    - **labelled facts** instead of "a · b · c" chains, and buttons that say verb + object;
    - **risk as a sentence** ("High risk · uses a native port") and **targets as neutral text tags**;
    - **a key (legend)** generated from the glyph registry;
    - canvases never draw text below 12 px: the canvas scrolls instead.
11. **One primary action in the title bar**, with a real verb ("Answer Q-3 · Search", "Approve brief"). It disappears when the view already shows the same act.
12. **Feedback:** toasts only confirm. Anything that blocks goes to Problems and to a **persistent banner** in the view.
13. **Copy as CLI** on every act the CLI can do: the IDE makes people decide, the CLI executes.
14. **Keyboard:**
    - Go to anything on ⌘K / Ctrl+K, with prefixes; Go to Type on ⌘O; Find Usages; Rename on ⇧F6 opens the refactoring preview, whose act proposes a spec flow; lens switch on ⌘⇧1–4 / Ctrl+Shift+1–4;
    - no shortcut on Option or AltGr alone (Italian keyboards);
    - `Esc` closes the drawer; focus is always visible.
15. **Panels:**
    - inspector and bottom panel stay closed until needed, and are remembered per view;
    - tabs are documents, with a preview tab;
    - theme, density and motion live in **Settings** (and the View menu), **never as toolbar buttons**.
16. **Visual identity:**
    - themes **Granite** (dark) and **Limestone** (light), grey-green neutrals, **one accent** (Glacier);
    - colour always carries meaning, and always together with a shape and a word;
    - **Atkinson Hyperlegible Next** for the UI and **Atkinson Hyperlegible Mono** for code, IDs and hashes;
    - **one animated moment only:** a small stamp with the hash when a gate passes.
17. **Hand code that stays is flagged and escalates.** When the engine cannot renew it, the three acts are in these words: **Keep my code**, **Accept regeneration**, **Adapt it myself**.
18. **Two-way flow, visible.** A change to the interview, brief or IR re-runs the gates and regenerates the targets. A code change goes the other way, then the gates re-run. The pipeline bar and the activity view show the re-validation as it happens.

---

## 2. Layout of the shell (from the last prototype)

Use the plan's §6 tokens. Measures are at "Regular" density; compact and comfortable scale rows and padding as §6.2 says.

```
┌ title bar 44 ─────────────────────────────────────────────────────────────────────┐
│ ● ● ●  [mark] sherpa  project ▾  flow ▾   [ Go to anything… ⌘K ]   needs you (2)  [Primary verb] │
├ pipeline bar 42 ─────────────────────────────────────────────────────────────────┤
│ CH-… title ▾ │ ●Interview ─ ●Brief ─ ◉ IR ─ ○ Code ─ ○ Integration …  gates as stations │ cost │
├──┬───────────────┬──────────────────────────────────────────────┬────────────────┤
│R │ Navigator     │ tabs 38 (accent underline 2 px)               │ Inspector      │
│a │ island        │ breadcrumb · read-only strip with its door    │ island         │
│i │ 260–300 px    │ editor / canvas (canvas colour)               │ 300–340 px     │
│l │               │                                               │ sections:      │
│40│ Project       │                                               │ File, Connec-  │
│px│ Issues        │                                               │ tions, Prove-  │
│  │ Structure     │                                               │ nance          │
│  ├───────────────┴──────────────────────────────────────────────┴────────────────┤
│  │ Panel (closed by default): Output · Problems · Findings · Usages · Rename      │
├──┴────────────────────────────────────────────────────────────────────────────────┤
│ status bar 26, 12 px: connection · engine/protocol · Ask sherpa… · calls · cost      │
└────────────────────────────────────────────────────────────────────────────────────┘
```

- **Islands.**
  - The window ground is `frame`. Navigator, editor, inspector and panel are **islands**: 12 px radius, 6 px gap, 1 px border at 70% of `line`. The editor island uses `canvas`; the others use `island`.
  - This is the JetBrains "Islands" look the owner chose; it replaces flat panes split by lines.
- **Title bar (44 px):**
  - traffic lights, the mark and the lowercase wordmark, the project and flow switchers;
  - **Go to anything** as a search field (up to 330 px, 28 px high, `island` background);
  - the **needs-you** count as a small amber bubble;
  - the **one primary action** (accent fill, 28 px).
  - Nothing else: no theme or density buttons.
- **Pipeline bar (42 px):**
  - the selected flow switcher (title + ID suffix);
  - then the **stages** of `flow.status` (`phase` on the plan's §4 spine) as small dots joined by short segments. Done stages are filled; the current one is accent with a soft ring and a bold label; later ones are hollow;
  - the **gates** are station chips using the state component (section 3), with their names;
  - on the right, the flow's cost (`flow.cost`).
  - As width shrinks: drop gate status words, then the words of stages that are not current, then collapse to one chip below ~1100 px.
  - With no flow selected, show the project summary (per-IR gate state), not empty dashed boxes.
- **Rail (40 px):**
  - icons (18 px in 32 px buttons, with tooltips) to switch the navigator's content: Project, Flows, Issues, Inbox, Hand code;
  - Settings at the bottom.
  - The active one uses `sel-active` with an accent icon.
- **Navigator:**
  - **Project** is a namespace-style tree: Briefs, IR grouped by kind (Compositions, Features, Ports, Domains) as **class-file-like rows** (section 3, IR row), Flows, Generated code per target, Native code per target, Hand code;
  - **Issues** lists findings and problems; **Structure** is the outline of the open file.
  - Rows are 28 px, 13 px text, versions in mono 11.5 px `ink-3`, count bubbles in `human-tint`. Frozen files show a lock.
- **Editor area:**
  - tabs 38 px: active tab on `canvas` with a 2 px accent underline; the close button shows on hover;
  - under the tabs, a breadcrumb, then the **read-only strip with its door** when the content is read-only (plan §5.1.3).
- **Inspector:**
  - sections with 11.5 px headers in `ink-3`: **File**, **Connections**, **Provenance**;
  - Provenance shows **provenance chips** whose underline style says where a statement comes from: solid = documented fact, double = developer decision, dotted = inference, dashed = assumption;
  - a **trace timeline** (dots on a vertical line) follows an IR element from interview turn → brief → IR → scenario → generated unit;
  - with nothing selected, show the open file's facts, not "Nothing selected".
- **Panel:** closed until something is put there. Output is a **run log**, one row per call: time, who (You / machine role), what, CLI command (Copy as CLI), cost.
- **Status bar (26 px, 12 px text):** connection state; engine and protocol version; the **Ask sherpa…** input (compact; it starts as one line); queued and running calls with Cancel; cost today.
- **Drawer:** the plan's non-modal right drawer, 336 px, `raised`, slide-in 220 ms with the enter curve, no scrim.

---

## 3. Components (build each once, in the theme module)

| Component | Spec | Used for |
|---|---|---|
| **State chip** | Pill 24 px high, radius 12, padding 0 9px 0 7px. Background and border come from the state's tint; glyph 14 px plus a **bold word** in `ink`. States: pass (filled check), human (person), fail (cross), run (spinner), paused, locked, not-run (dashed border, hollow ring). | Gates, the pipeline bar, tree rows, cards |
| **Gate station** | State chip 26 px with the gate name; the current gate has an inset 1 px `line-strong` ring. | Pipeline bar |
| **IR row "Line"** (wide lists) | Grid of a 22 px kind glyph plus two lines. Line 1: the ID in mono 13 px, prefix in `ink-3` and name in bold, then the version in mono 11.5 px and a dashed "draft" tag. Line 2: the status in the state colour, plus risk. **High risk adds a hatched 4 px stripe** on the left edge (`#B5156C` / `#EF6FB4`). | Review lists, inbox |
| **IR row "Badge"** (tree) | Grid 24 px kind emblem · ID · state chip (19 px) · risk square 20 px, with a detail line under it. | Navigator tree |
| **Kind glyphs** | One per IR kind: domain (circle), port (hexagon), composition (double outline), feature (rounded rectangle), profile (dashed pill). The same glyphs are used in the tree, the graph and the legend. | Everywhere an IR file appears |
| **Gate card** | State · labelled facts (right). Then **one cause box**: tinted, 3 px left border, the cause in words and the single act button. Then the checks list (16 px glyph · name · quiet result). Then the footer: act, condition in words, facts. | Brief review, IR freeze, Code check, Integration check |
| **Labelled facts** | `label value` pairs in 12 px, the label in `ink-3`, gap 2 px 12 px; hashes as "#" plus 8 characters. | Headers, cards, footers |
| **Read-only strip** | One line: why it is read-only, plus the door button (for example "Read-only: a frozen version never changes · Propose change… · Edit the code"). | IR, generated code, canvas |
| **Finding card** | 3 px left border by severity. Title, element chip, quote of the evidence on an `island` background, **why it did not block** when advisory, then the acts. | Findings, review |
| **Code line diagnostics** | A tinted line background (amber warning, accent change), with a short marker at the line end. | YAML and code editors |
| **Legend (Key)** | Generated from the glyph registry; opened from the panel header and the canvas corner. | Canvas, graph, tree |

Typography: 13 px on a 20 px line for the UI; 12–13 px mono for code; headings 16 px (cards) and 21 px (pages), weight 650. Never larger UI text "for clarity": density is part of the identity.

---

## 4. Screen by screen, restated for sherpa today

| Prototype screen | IDE today | Keep / adapt / drop |
|---|---|---|
| **Hybrid shell** (title bar, pipeline bar, rail, navigator, editor, inspector, panel, status bar) | Toolbar of text buttons, flat panes | **Keep**: rebuild per section 2. Theme and density move to Settings. |
| **App storyboard** (features as regions with mini screens, entry pin, tab-bar hub, cross-feature links, port nodes; Screens / Features density; filter by feature, minimap, Fit) | `ir.graph`, composition and features read; layered layout (I7) | **Keep the look**: features as regions and screens as wireframe cards with their state names. Links aggregate ("2 links"); the entry pin and the port as a hexagon node. Screens/Features toggle, minimap with a clear viewport frame, Fit. Data stays as I7 reads it. |
| **Screen level split** (YAML left, canvas right) | Separate views | **Keep**: at Screen zoom, open the split. A canvas click reveals the YAML key (`ir.refs` / outline) and opens Connections. |
| **IR editor** (one row of lenses; corner sub-diagram; Split off by default and draggable) | Version chips, lens tabs, an edit panel under the YAML | **Adapt**: one header line (ID, version switcher, state, risk sentence, acts). One row of **lenses**: YAML · Markdown · Graph · Vectors · Views (⌘⇧1–4). Findings in the margin with code line diagnostics, not a list under the editor. **No element editing** (owner decision, see 4b P1): the read-only strip offers Propose change… and Edit the code. |
| **G2 review room** (list left; finding detail right with claim and evidence side by side; footer "N left") | One line per finding | **Adapt**: two panes over `finding.list`. Left: the IR rows and their findings. Right: the finding card with the quote and the element, why it did not block, and the acts (`finding.answer`, `finding.decide`). A sticky footer with what is left. Keep the plan's §0.4: no per-element signatures; questions go to the person. |
| **Inbox** (grouped by who answers, `j`/`k`/Enter, verb on every row) | Exists | **Restyle** with IR rows and state chips; one verb per row. |
| **Approval** | The packet drawer | **One generic "approve this packet" drawer** (plan §0.4.4). The packet is shown as returned; Sign is enabled only after the packet is read to its end. |
| **Code view** (file and source at full height; G3 as one expandable line; Open in Xcode / Android Studio in the header) | Exists (I5, I8) | **Adapt**: the header with the file, a pill for generated / native / hand, target tag and Open in Xcode / Android Studio. A one-line Code check strip that expands. The read-only strip with "Edit to start a code flow". |
| **Hand code and drift** | Table (I6) | **Restyle**: rows with state chips. The three acts in the owner's words, with the proposal's diff beside the person's code. |
| **Welcome** (mark, "New sherpa project…", "Open folder…", `sherpa init` as copyable CLI, recent projects) | Opens straight into a project | **Add** when no project is open. |
| **Settings** (one line "Approvals: any team member · official branches are protected by your source control") | Settings exist | **Add** that line. Theme, density and motion go here. |
| **Atlas with contour rings** | – | **Drop.** The owner and the reviewers chose a computed layered graph (the IR view's Graph lens and the storyboard). |
| **Twin native phone previews** (iOS and Android frames) | – | **Drop** native-looking frames: wireframes are neutral paper (plan §5.1.8). Where scenario states are shown, use `ir.views` as neutral wireframes. |
| **Role switch, maker-checker, "waiting for tech lead"** | – | **Drop** (decision of 11 December, confirmed on 14 December). |
| **Sandbox with auto-validated IR patch** | Flow B (code editor + Start code flow) | **Drop the sandbox chrome.** Keep its intent through flow B: the code editor beside the IR element, and the pipeline bar showing the re-validation. |
| **Demo, Test path, "Perché così", OS switch** | – | **Drop**: prototype-only tools. |


### 4b. The Change (the last prototype's bilateral flow), restated for sherpa today

The last prototype replaced the sandbox with **the Change**: one object, like a pull request, with its own branch and worktree and two modes, **Spec** and **Code**, that alternate without losing context. sherpa today has exactly this object: the ChangeRecord `CH-n`, with flow A (spec) and flow B (code) on one phase spine. So:

| Prototype (P = principle of the Change study) | sherpa today | In the IDE |
|---|---|---|
| **One Change, two modes** (Spec, Code); branch or worktree | `flow.start {mode: spec|code, worktree?}`; one record per flow | Show the flow as **the Change**: a title, a mode toggle label (Spec / Code) taken from `flow.status.mode`, and the branch or worktree. The pipeline bar follows it. |
| **P1 · IR read-only.** No cursor in the IR text; the strip says "Read-only" with two doors: **Propose change…** (Spec mode) and **Edit the code** (Code mode) | The engine also offers a person's direct element edit (`ir.edit`, recorded as theirs), which I4 built | **Owner decision (14 December): the user never edits the IR; an IR change is only the result of one of the two flows.** The YAML is **always read-only**, frozen or draft. The only doors are **Propose change…** (a spec flow with an intent) and **Edit the code** (the code editor and flow B). **Remove from the UI** "Edit element", the edit tray and "Start a flow from this edit". Leave the view-model and client code in place, unused, so no logic changes. Write a follow-up: the engine side (`ir.edit`, the direct-edit entry of flow A) is decided in the post-IDE follow-up. |
| **Three entry points:** from code ("Edit in a Change"), from an IR element ("Propose change…"), from a finding ("Fix in a Change") | `flow.start` from a diff, an intent or an IR edit | The same three buttons, each mapped to the existing start dialog. |
| **P2 · Verify** before the backport: an advisory, cheap static check of the edit; findings in the gutter and a Verify pane | `flow.verify` where the protocol offers it; findings by `finding.list` | A Verify pane and gutter marks when the flow's `next` is a verify step; advisory findings shown as advisory. |
| **P3 · Three-column confirmation:** code, proposed IR patch, impact on the other platform; a choice per element | The Behavior packet and the diff reader's questions; per plan §0.4 one green light, questions during iteration | Use the **three-column layout** to present the packet: code \| IR change \| other target. Decisions arrive as questions (`waiting.questions`), and the act is the single approve drawer. No per-element Accept/Reject buttons. |
| **P4 · Semantic equivalence**, not zero diff | Gates G3/G4 and vectors | Show what proved equivalence (tests, vectors, API surface) as labelled facts. |
| **P5 · Alignment per element:** aligned, syncing, in conflict, platform-only; a chip per target in the status bar, dots in the navigator, a matrix | Lock states and drift (`drift.check`, `hand.list`) | A per-target alignment chip in the status bar and dots in the navigator, derived from lock and drift states (`in-change` = syncing, `edited`/drift = conflict, platform-only from the record). |
| **P6 · Regeneration plan** before regenerating: what regenerates, what is reused, what is protected, what is in an open Change | Partly in the Result packet | Show it inside the packet view when the packet lists it; otherwise a follow-up. |
| **P8 · Frozen is immutable:** a change to a frozen IR opens a new draft version with its impact report | `ir.bump` with an impact report | No separate **Open next version…** or **Bump** in the UI: the user does not change the IR (4b P1), so a new draft version comes from the flow that changes the file. Show the version and the impact report the flow produced. |
| "Keep both as variance" / "Extract to native block" / "Describe instead" per line | The ladder (token, platform-only, backport, seed, unit) | Present the ladder outcome with these plain words where they match a rung. Do not invent acts the engine lacks. |

---

## 5. What the screenshots of I2–I8 show today (checklist)

Fix each item, or say in the report why it stays:

- [ ] Theme and density buttons in the toolbar → move to Settings and the View menu.
- [ ] Gates as identical dashed boxes ("Code check · Android G3") → stations with state chips and names; codes in tooltips only.
- [ ] No stages in the bar → the stage spine from `flow.status`.
- [ ] Flat panes split by lines → islands on `frame`.
- [ ] Text tabs Project / Flows / Structure → rail plus navigator content; Structure as the outline of the open file.
- [ ] Inline "✓ G2 passed ▲ 33" in tree rows → IR row Badge with a state chip and a count bubble.
- [ ] Larger text and taller controls than 13 px / 28 px rows → back to the §6.2 density.
- [ ] Edit panel and findings list pushing the YAML away → remove the edit panel (no IR editing, 4b P1); findings as margin diagnostics.
- [ ] Inspector "Nothing selected" → the open file's facts.
- [ ] Storyboard: screens floating in empty space, an over-dark minimap → features as regions, a fitted initial zoom, a light minimap with a viewport frame.
- [ ] "Ask sherpa" as a wide field in the status bar → compact input, one line.
- [ ] "Sherpa IDE — /private/tmp/…" in the window title, "Sherpa IDE.app", "Sherpa IDE stopped unexpectedly" → "sherpa IDE — <project name>", "sherpa IDE.app", "sherpa IDE stopped unexpectedly".
- [ ] The packaged app has no icon → the `.icns` from the logo.
- [ ] The IR side panel's **edit**, **Bump** and **Rename** (I4, listed in the I9 report) → change them as in 4b P1. There is no element edit and no Bump (a new version is the result of a flow, P8). Rename keeps its preview, and its act proposes a spec flow.
- [ ] Copy as CLI missing on acts → add it where the CLI has the command (rpc table `cli`).

---

## 6. Acceptance for I10

1. **Captures.** For each view (shell with a file open, tree, pipeline bar during a flow, IR YAML lens, Graph lens, storyboard at the three zoom levels, Screen split, review, inbox, approval drawer, code view, hand code, welcome, settings), take captures at 1440×900 in Limestone and Granite. Put them in `docs/ide/reports/I10/`.
2. **Side by side with the prototype:** open `docs/ide/design/prototype/prototype_ide_sherpa.html` in a browser at the same size and theme, take the matching captures (use `#demo` and `#demo-change` to reach each state), and put each pair side by side in the report. The prototype is HTML on sample data: compare layout, density, components and wording, not data.
3. **Measured tests** over the theme module, plus one layout test of the shell's geometry:
   - UI text 13/20;
   - row 28;
   - title bar 44, pipeline bar 42, rail 40, status bar 26, tabs 38;
   - island radius 12 and gap 6;
   - drawer 336;
   - no toolbar control for theme or density;
   - contrast AA for text and state glyphs on their tints (already in §6.2).
4. **Unchanged behaviour:** all I1–I9 tests (165 at the end of I9), the call-log assertions and the file-write audit pass, with no change to their expectations. The only exceptions are tests that assert a label this brief renames or moves; list each one in the report.
5. **I9's checks again:** `cargo xtask package` (with the icon and the lowercase name), `cargo xtask budget 3` (no budget worse than in I9), and the accessibility-tree reading with the new names.
6. **Report:** what changed per view, the side-by-side captures, every item of section 5 checked or explained, follow-ups for anything that needs the engine. Then **stop for the owner**.
