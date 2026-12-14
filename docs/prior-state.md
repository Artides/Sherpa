# Sherpa before the rewrite: prior state

Written on 2026-12-10, from a read-only study of the repository `Artides/Sherpa` at `develop` = `1901344`. This file is the only thing carried over from the earlier implementation.

Backup of everything described here: `/Users/clapis/code/sherpa-backup/sherpa-before-rewrite.bundle` (`git bundle create --all`, checked with `git bundle verify`: "The bundle records a complete history"; SHA-256 `72da0003b2d492d99d28a28a4f0c4e8495bdb66c5836985e844cc2a8de4c36b9`). It holds `develop`, `main` and `origin/s14-gaps`. Restore with `git clone sherpa-before-rewrite.bundle`.

How this was verified: files, `git log` and `git diff` were read; the Python test suite was run on an exported copy of `develop` outside the repository (286 passed in 46 s, Python 3.14). The IDE's tests were not run (no `node_modules`). No real build with a model or a toolchain was run. `gh` is not installed, so pull requests and issues were read through `git ls-remote` only.

## 1. What exists and how far each part got

The earlier Sherpa is a Python engine (about 8,250 lines in `tools/`, 2,240 lines of tests) with an Electron IDE shell. 106 commits on `develop`, all dated 2026-12-09 and 2026-12-10; the first is titled "Jarvis IR v0.3". Its method: a developer is interviewed, a YAML IR is written (one file per entity: `app`, `type`, `service`, `logic`, `screen`), and a pipeline translates it into Swift and Kotlin. Models write two files per feature (machine and screen); programs write the rest, tests included.

### Branches

| Branch | State |
| --- | --- |
| `develop` (local and remote) | 106 commits. The whole project. |
| `main` (local and remote) | 1 commit, "Initial commit": `LICENSE` and a `README.md`. It is the remote's default branch. |
| `s14-gaps` (remote only) | 2 commits not in `develop`, forked before the one-file-per-entity restructure. Adds IR constructs from the pilot (errors that carry data, `navigate: root`, `reject`, `sameAs`, formats in placeholders, `titleWhen`/`variantWhen`, notices, `back: false`, components defined once) to schema, checks, interpreter, generators and runtime. No tests, no examples, no README or contract changes. Abandoned half-way. |

No tags. No pull-request refs on the remote. One worktree, no stash.

### Parts

| Part | What it is | Works | Broken, unproven or abandoned |
| --- | --- | --- | --- |
| IR and schemas (`schema/`, 7 files) | JSON Schemas for the IR (1,570 lines), entity header, profile, design system, l10n, models, quality | Complete for what the README describes: machines, forms, computing guards, time, scripted answers, app machines, sheets as flows | `kind: native` (the escape hatch) is in the schema and no generator produces it. Nested states decided (O1), not built. Naming slots and `x-` annotation side file decided (O6, O8), not built. |
| Checker (`checks.py`, `entities.py`, `positions.py`) | Every check beyond the schemas; declared dependencies must equal used ones; messages with file and line | Tests pass | — |
| Reference interpreter (`interpreter.py`) | Executable semantics of the IR: machines, a virtual clock, the app (stack, emits, subscriptions, flows) | Tests pass; scenarios and journeys run on it | No nested or parallel states; a delay cannot outlive its state. |
| Scenario score (`mutants.py`) and traces (`traces.py`) | Mutates each machine one change at a time and reports the share the scenarios catch; random event sequences become hidden tests | 76–100% on the examples | Score only warns by default. |
| Generators (`swift.py`, `kotlin.py`, `gen.py`, `signatures.py`) | Deterministic build files, types, services, strings, tokens, app root, four kinds of tests | Tests pass against stubs | In the first build of a real app most failures were the generator's (resource qualifiers, a non-optional field emitted null); fixed since. |
| Build pipeline (`pipeline.py`, `models.py`, `toolchain.py`, `regen.py`, `written.py`) | Plan, translate per feature, static checks, build and test, repair, escalation, design review, lint; regeneration from an IR diff; hand-edit guard with discard or freeze | Measured on three examples: pass^3 6/6, about $0.02 and 56 s a build with Haiku | The tests replace model and toolchain. Design review off by default (cost ×6). Every prompt carries every token and string (about 85k tokens a call on the pilot). iOS has no size or complexity linter; detekt is pinned to an alpha. |
| IR writer (`write.py`) and conventions (`conventions.py`) | A model writes one entity file from a brief, with corrections and escalation; team Markdown given to code-writing models only | Tests pass | Never run with a real model. Nothing checks that a convention was followed. |
| Forbidden-API check (`check_generated.py`) | Regexes for networking, file, process and reflection over model-written files | Tests pass | No real build since. |
| Read-back (`describe.py`, `statements.py`, `words.py`, `confirm.py`, `review.py`) | Scenarios as yes/no statements with content-based identity; a sentence per transition (Italian, English); an advisory spec review | Tests pass; spec review found 8/8 planted defects with Sonnet | — |
| Importers (`import_tokens.py`, `import_strings.py`) | DTCG tokens and key-based strings from an existing app | Used on the pilot (1,280 of 1,428 tokens, 1,696 strings) | Types, service contracts and draft-from-code not built. `tokens.dark.json` is written and read by nothing. |
| Translators (`translators/ios`, `translators/android`) | `CONTRACT.md`, `DESIGN.md`, hand-written runtime, import and forbidden lists | Both platforms in parity | Profiles declare HTTP clients nothing generates (real back end, 14.8, planned). |
| Examples (7 demos, 152 files) | Complete projects, also the tests' fixtures | All check | Only `notes-demo` has a hand-written reference; it predates forms, time and wizards. |
| Interview (`interview/GUIDE.md`, one simulated brief, a skill pointing to the guide) | The interviewer's prompt | Complete as a procedure | Runs in whatever assistant reads it; no engine-run interview, no recorded run. |
| Matrix (`matrix/`) | pass^k measurements over repeated builds | Results for orders, expenses, gym | Not measured: signin, signup, otp, one-file-per-entity, the writer, conventions. |
| IDE (`ide/app`, about 1,900 lines of TypeScript) | Electron shell: sandboxed renderer, project host, the Python engine over JSON-RPC on stdio | A checks viewer: opens a folder, re-runs checks on change, lists problems, shows a file read-only | 8 of 10 interface steps not started (map, editing, confirmation, build, code, conversation, thumbnails, interview). Engine methods `draft.evaluate`, `words.get`, `statements.answer` and the build worker are never called. Only the macOS package was tried. End-to-end tests not run since the examples were split. No CI for it. |
| Studies (`explore/`, `ide/explore/`) | Extensions, nested states, conventions scope; IDE architecture, storyboard, devices, MCP extensions, naming, UX, three visual mockups, an MVP mockup | Decisions recorded in `PLAN.md` (O1–O8) and `ide/BRIEF.md` | The extension system (manifest, lock, user level), device previews, Appium journeys and MCP extensions are unbuilt. No person ever tried a mockup. |
| CI (`.github/workflows/ci.yml`) | `pytest -q` on Python 3.12 | — | Results not readable from here. |

### The pilot

`PLAN.md` describes a pilot on a production app kept outside the repository: about 165 screens, 2 brands, 12 countries, 18 locales, hearing aids over Bluetooth, camera. Of its 44 UI patterns, 12 fit the method, 14 need a small extension, 18 a hand-written native component. Planned and not built: real back end (14.8), brands and modes (15.1), localization at scale (15.2), a catalogue of native components (15.3), app life (15.4), devices (16).

## 2. Ideas and requirements the new prompt does not cover

Each is a question. Nothing below is reused unless approved.

### Where the old project and the prompt disagree (the prompt wins unless you say otherwise)

1. **A model's opinion never failed a build** (D2): reviews were advisory, and a study in the repository showed more prompt text lowering first-time passes. The prompt lets the verifier fail G2 and G3. Confirm that verifier findings block, or should they block only when backed by a deterministic check?
2. **A hand edit could be frozen** (`frozen.yaml`: the file is kept and never regenerated). The prompt has no patch mechanism. Confirm freeze is gone and a hand edit is always reverted?
3. **The design review rewrote code behind the tests.** The prompt says reviews flag and never rewrite. Confirm dropped?
4. **Team conventions applied only in translation**; the interview and the IR stayed free of them (O6). The prompt gives team rules and skills to the spec author and checks each rule against the IR at G2. Should rules be split into spec-side and code-side, or do all rules reach both?
5. **One IR file per entity, in namespace folders, so the folders show the structure** (step 17, directed the same day as this prompt). The prompt fixes one file per vertical feature plus shared domain files. Confirm the entity layout is dropped?
6. **The IR described the screen's components**, with accessibility required by the schema, and screens were drawn and checked in every state and language. The prompt's feature IR has a view-state contract and no layout. Where does the view's content (texts, components, accessibility labels) come from: the IR, the pack, or the implementer's judgment?
7. **People reviewed the IR, never the code** (D1). The prompt puts a human pull-request review of generated code in G3. Confirm?

### Ideas with no counterpart in the prompt

8. **Mutation score of scenarios**: the engine mutated each state machine and reported which changes no scenario notices. Add it to G2's deterministic layer as a measure of scenario quality?
9. **Random traces**: event sequences run on a reference interpreter and replayed on both platforms. The prompt's vectors come from CEL; state machines also need an executable semantics to produce expected states. May the core contain a reference interpreter for IR state machines, and should traces feed G4 parity?
10. **Yes/no read-back**: each scenario turned into a plain sentence the developer confirms once; the answer holds until the words change. Use it for the human layer of G2?
11. **Plain-language sentences per transition** (for the IDE's storyboard), in the project's language. A projection beside Mermaid, now or later?
12. **Time in the IR**: delays, countdowns, a virtual clock in tests. In the core in v1, a profile, or later?
13. **Forms and validation** (input kinds, per-field rules, error texts) and **scripted service answers** (a list of answers per call for tests and previews). Core, profile, or later?
14. **Localization and design tokens** as project inputs, with importers from an existing app (DTCG tokens, string files). The prompt names them only under L2. Are strings and tokens in scope for the skeleton, and are importers wanted later?
15. **Starting from an existing app** instead of an interview (draft from code). Out of scope for now?
16. **pass^k**: every measurement repeated k times, since one run proves nothing. Should G0's metrics be taken over k runs, and with what k?
17. **A plan and a cost estimate before a build**, from the history of past builds. The prompt has budgets and no estimate. Add `sherpa plan`?
18. **What the interview could not express** went into `deferred.md`, told to the developer in the same round. In the new method this is the ladder plus open questions; is a separate record wanted?
19. **Interview rules**: at most five questions a round, each with a proposed answer so that "ok" is a full reply; the request kept verbatim. Keep these as the interviewer's rules?
20. **Other providers** existed (Claude Code CLI, OpenAI-compatible, a shell command). The prompt configures only Anthropic. Is a Claude Code or command provider wanted for developers without an API key?
21. **A forbidden-API check** on model-written code (networking, files, processes, reflection). Add it to G3's deterministic layer beside the dependency allowlist?
22. **Nested states** were decided for the core (O1). Does the new IR's state machine allow hierarchy?
23. **The pilot app** (Bluetooth devices, brands, 18 locales): is it still the target after the skeleton, and should its needs steer the M0 schema?
24. **The Electron IDE and its studies** (storyboard, change-as-draft, stage bar, MCP extensions per stage) are removed by the wipe. Is anything from `ide/BRIEF.md` a requirement for the server's API in this pass?
25. **The constructs of `s14-gaps`** were never merged. Are any of them requirements?

### About the repository

26. **License**: the old tree has `LICENSE` (Apache-2.0), also on `main`. "Carry over only the report" would leave the fresh `develop` without one. Add Apache-2.0 again, another license, or none?
27. **`main`** is the remote's default branch and cannot be deleted without changing settings. It will keep its initial commit. Do you want to change the default to `develop` yourself?
28. **`CLAUDE.md`, the `sherpa-interview` skill and CI** are removed. Should the fresh `develop` get a new `CLAUDE.md` and a CI workflow in M0?

### Environment

- `gradle` is not installed (needed at M3 unless the sample project carries a Gradle wrapper). `ANDROID_HOME` is not set; an SDK exists at `~/Library/Android/sdk`.
- Node.js is 25.9.0, which is not an LTS release. The prompt asks for a current LTS.
- `gh` is not installed.
- The npm name `sherpa` is taken (version 0.1.8), so the package needs a scoped name.
- Xcode 27.1, Swift 6.4 and OpenJDK 21 are present.

## 3. What the wipe removes

**Branches**

- `develop`: replaced by a new root commit and force-pushed. Its 106 commits stay only in the bundle.
- `s14-gaps` (remote): deleted. Its 2 unmerged commits stay only in the bundle.
- `main` (local): deleted. `main` (remote): kept, because it is the default branch.

**Pull requests**: none exist; nothing is closed. **Tags**: none. Issues are not touched.

**Files and folders** (350 tracked files, all of them):

| Path | Files | Content |
| --- | --- | --- |
| `tools/` | 48 | Command-line tools and the `sherpa` Python package |
| `schema/` | 7 | JSON Schemas |
| `translators/` | 19 | Contracts, design principles, runtimes, lint and import rules for iOS and Android |
| `templates/` | 7 | The project template |
| `examples/` | 152 | Seven demo projects and the hand-written reference |
| `tests/` | 26 | The Python tests |
| `interview/` | 2 | The interview guide and a simulated brief |
| `matrix/` | 8 | Model configurations and measured results |
| `explore/` | 3 | Studies |
| `ide/` | 70 | The Electron IDE, its plan, brief, studies and mockups |
| `.github/` | 1 | The CI workflow |
| `.claude/` | 1 | The `sherpa-interview` skill |
| root | 6 | `README.md`, `PLAN.md`, `CLAUDE.md`, `requirements.txt`, `.gitignore`, `LICENSE` |

**Legal files**: `LICENSE` (Apache License 2.0) is removed from `develop`; a copy remains on `main`.

**Untracked**: only Python caches (`__pycache__`), removed with the tree.
