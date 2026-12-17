# The functional specification of sherpa

This folder is the **only source of behaviour** of the greenfield engine (decision 0206, plan §2). Code follows it; a test proves each rule. When a rule turns out wrong during implementation, the spec changes first, with a dated note, and the change is shown to the owner at the next stop.

## Files and review packages

| File | Area code | Package |
|---|---|---|
| `00-principles.md` | `PRIN` | SP-A |
| `01-records.md` | `REC` | SP-A |
| `02-ir.md` | `IR` | SP-A |
| `03-expressions.md` | `EXPR` | SP-A |
| `04-semantics.md` | `SEM` | SP-A |
| `05-interview-brief.md` | `BRIEF` | SP-C |
| `06-ir-writing.md` | `WRITE` | SP-C |
| `07-gates.md` | `GATE` | SP-C |
| `08-flows.md` | `FLOW` | SP-C |
| `09-generation.md` | `GEN` | SP-B |
| `10-packs.md` | `PACK` | SP-B |
| `11-models.md` | `MODEL` | SP-B |
| `12-eval.md` | `EVAL` | SP-C |
| `13-targets-release.md` | `REL` | SP-C |
| `14-protocol.md` | `PROTO` | SP-D |
| `15-diagrams.md` | `UML` | SP-D |
| `16-reference-app.md` | `APP` | SP-A (brief), SP-D (scenarios) |

Package status: SP-A accepted 2026-12-16; SP-B accepted 2026-12-16; SP-C accepted 2026-12-17; SP-D drafted; recommendations taken under 0210 (2026-12-18; the owner reviews them before M11).

## How a file is written

Each file has, in this order:

1. **Purpose**: two or three sentences.
2. **Concepts**: the nouns the rules use, defined once. A term defined in another file is linked, not redefined.
3. **Rules**, grouped under headings. Each rule:

   ```markdown
   #### FS-IR-07 A file's ID is unique in the project

   Two IR files with the same `id` make the project invalid: both files get the diagnostic `ir/duplicate-id`, and neither enters the project.

   - **Source:** decision 0012; old docs `docs/sherpa.md` §3.1.
   - **Acceptance:**
     - `fs_ir_07_duplicate_ids_are_refused`: *Given* two files with `id: lend.loans`, *when* the project is loaded, *then* both report `ir/duplicate-id` at the `id` value and the project has neither.
   ```

   - IDs are `FS-<AREA>-<nn>`, numbered in the file, never reused. A withdrawn rule keeps its number with "Withdrawn" and a reason.
   - The statement is normative and testable: it says what happens, not how it is coded. "Must", "never", "exactly one". No Rust names, no module names, no TypeScript names.
   - **Source** names where the behaviour comes from: an owner decision (P-A…P-G, OD-n, T-n, CR-1 §n), a numbered decision (`NNNN`), an old document section, or "observed behaviour" (read from tag `ts-oracle-2`, with the file and what was seen; the *what*, never the *how*). A rule new in the rewrite says "new (plan §x)".
   - **Acceptance** lists at least one scenario. Its name, in `snake_case` starting with the rule ID, is the name of the Rust test that proves it (`// spec: FS-IR-07` on the test). `cargo xtask trace` checks both directions.
   - Diagnostics are named by rule ID strings (`ir/duplicate-id`), never by message text. Message texts live in one catalogue and are not part of the spec unless a person must see exact words.
4. **Deliberate differences**: every place where the new engine behaves differently from the old one, with the reason. This is the list the owner reviews first.
5. **Open questions**: numbered `Q-<AREA>-<n>`, each with a recommendation. An unanswered question blocks only the rules that cite it.

## Words

- **Person**: whoever uses sherpa (developer, owner, reviewer). Sherpa has no roles (P-B).
- **Engine**: the sherpa program. **Model**: an AI model called through a provider. **Tool**: an external program (Xcode, Gradle, git, ssh-keygen).
- **Project**: a folder with `.sherpa/` in it. **IR file**: one versioned YAML file of the IR.
- **Act**: something only a person does, bound to the hash of what they were shown.
- **Must / never** are requirements; **may** is a permission.
