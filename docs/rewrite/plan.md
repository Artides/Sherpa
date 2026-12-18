# sherpa: a greenfield engine in idiomatic Rust (plan)

**Status:** proposal for the owner, 2026-12-16, revised after the owner's six decisions of the same day. **Amended 2026-12-18** (decision 0211): milestone M10R, an independent review of every milestone against the specification, before M11. **Home:** `docs/rewrite/plan.md`. **Supersedes** my earlier rewrite plan and wave S7 of `docs/followup/plan.md`. **Absorbs** the S3–S6 build part, CR-1, Stream I-2 and S5-08's `pack-tool`.

Nothing was changed, built or run to write this, and no model was called. I could not check crate versions or features online: every third-party crate named here is a candidate, confirmed or replaced by a spike in milestone M0.

---

## 0. The decisions this plan executes

| # | Owner's decision (2026-12-16) | Consequence here |
|---|---|---|
| 1 | No TypeScript idiom adapted or derived | No crate of `sherpa/rust` is reused as code. Standards and maintained Rust crates replace the ports (§3.6–§3.9). |
| 2 | TypeScript dies now | No oracle, no differential harness, no lifted tests. A written functional specification is the only source of behaviour (§2). |
| 3 | The Notes sample is dropped | New formats, new hashes, a new reference app built through the new workflows (§4.4). OD-30, OD-31 and OD-32 retire. |
| 4 | CR-1 is built in | The interview is two-phase and uncapped from the first line of code (§3.11). |
| 5 | The IDE is rewritten afterwards | This plan ends with the engine-side contract (§7.6) and the UML model (§7). |
| 6 | All functionality and flow decisions stay | Listed as invariants in the specification's first chapter (§2.2) and tested (§4). |

**Effort:** about 80–98 session-days, low-to-medium confidence. For comparison, the path it replaces was roughly 33–41 (S7-R3…R9) + 29.5 (CR-1) + the S3–S6 build items, which the old plan never totalled.

---

## 1. The repository: what stays, what goes, where the branch starts

### 1.1 Branch

Cut **`sherpa/rewrite` from `sherpa/rust` @ `961c40f`**. That commit holds every document the specification is written from: the plan with OD-32 and OD-33, CR-1 with the owner's answers, the two architects' analyses, the S0–S2 and S7 reports. `sherpa/followup` @ `02ee0fb` lacks CR-1 and the last plan amendments.

Before the first commit, tag `961c40f` as **`legacy-final`** (local). `ts-oracle-2` already marks the TypeScript engine. Both tags are archives only.

### 1.2 The first commit ("reset for the greenfield engine")

| Path | Action | Why |
|---|---|---|
| `src/`, `test/`, `scripts/`, `package.json`, `package-lock.json`, `tsconfig.json`, `vitest.config.ts`, `dist/` | **delete** | Decision 2. |
| `crates/` (all 13), `xtask/`, `diff/`, `Cargo.toml`, `Cargo.lock` | **delete** | Decision 1. See §1.3 for what is kept as a lesson. |
| `examples/notes/` | **delete** | Decision 3. |
| `evals/cases/` (24 Notes cases) | **move** to `docs/rewrite/inputs/evals/` | Input for the new G0 cases; none runs. |
| `schemas/` | **move** to `docs/rewrite/inputs/schemas/` | Design input for IR format 1.0 (§3.2). The new schemas are generated from Rust types. |
| `packs/` | **move** to `docs/rewrite/inputs/packs/` | The Swift and Kotlin in the templates, `architecture.yaml`, `rules/`, `skills/` are platform knowledge worth keeping as input. The 12 `.mjs` scripts (488 lines) and `{node}` are not carried over. |
| `prompts/` (24 files), `profiles/` | **move** to `docs/rewrite/inputs/` | Prompts are prose, not TypeScript. Each is rewritten for the new formats and CR-1, and stays blocked for real use until G0 accepts it. |
| `docs/sherpa.md`, `README.md`, `docs/protocol.md`, `docs/ir-reference.md`, `docs/packs.md`, `docs/ide-guide.md`, `CLAUDE.md` | **keep**, each with a first-line banner "describes the engine before the rewrite; input to `docs/rewrite/spec/`" | They are the main source of the specification. Rewritten or regenerated in M11. |
| `docs/decisions/0001…0191` | **keep** | The reasons behind the functionality. Cited by the specification. |
| `docs/decisions/0192…0204` | **keep**, marked "superseded by the greenfield rewrite" | History of the port. |
| `docs/followup/`, `docs/m*/`, `docs/followups.md`, `docs/review/`, `docs/parallel.md`, `docs/prior-state.md` | **keep** | History and inputs. |
| `ide/`, `docs/ide/` | **untouched** | The IDE is rewritten after this plan (decision 5). |
| `.github/workflows/ci.yml` | **replace** | Rust jobs only (§4.6). |
| `target/oracle/` (worktree) | **remove** | No oracle. |

Decision 0205 is cited by four commits and has no file. The rewrite's decisions start at **0206**; the first one records that 0205 was never written.

### 1.3 The non-JS crates: code or lesson

All five are shaped after their TypeScript modules: the store lists folders "in JavaScript's order" and writes JSONL with JavaScript's `JSON.stringify` (0200, 0204); the clock reproduces V8's date leniency (0200); settings join paths "as Node joins them" (0199); `sherpa-exec` keeps `{node}` (`crates/sherpa-exec/src/lib.rs:53-60`). **None is kept as code.** What they teach is kept in the specification:

| Crate | Lesson carried into the spec | Fresh design |
|---|---|---|
| `sherpa-store` | Write to a temporary file beside the target, fsync, rename. A JSONL line torn by a crash is cut before the next append. A two-phase journal makes an apply atomic. | §3.10 |
| lock (in `sherpa-store`) | One writer per project; a reader never takes it; a dead holder must not block. | An OS advisory lock (`flock`) on `.sherpa/lock`, released by the kernel when the process dies; the holder's record is written inside for the message. No PID probing. |
| `sherpa-signing` | Keys never leave the machine; a `key` is a path; `ssh-keygen -Y sign`; identity from git when signing is off. | Same behaviour; in-process verification with a maintained SSH crate is an M0 spike. |
| `sherpa-exec` | No shell; own process group; SIGTERM then SIGKILL; a scripted answer file for tests; an exec log. | `ToolRunner` trait on tokio (§3.5). |
| `sherpa-settings` | The scopes (machine, identity, project, secret) and the resolution order. | Typed, in `sherpa-pack`. |

---

## 2. The functional specification

### 2.1 Rules for writing it

- It lives in `docs/rewrite/spec/`, in English, one file per area.
- **Sources, in order:** the owner's decisions (P-A…P-G, OD-1…OD-33 where still valid, T1…T9, CR-1 §12.1 and §11.1), `docs/decisions/`, `docs/sherpa.md`, `README.md`, the S0–S2 reports, `docs/protocol.md`.
- **TypeScript is read only to learn what the engine does** when the documents are silent or disagree, with `git show ts-oracle-2:<path>`. Each such reading is written in the spec as "observed behaviour", with a decision to keep or change it. No TypeScript structure, name or text is copied as design.
- **Every rule has an ID** (`FS-<area>-<nn>`), its source, and at least one acceptance scenario in Given/When/Then. The scenario's title is the name of the Rust test that proves it.
- **Changes from the old engine are listed** at the end of each file ("Deliberate differences"), so the owner sees them in one place.
- `cargo xtask trace` fails when a rule has no test annotated `// spec: FS-…`, or a test names a rule that does not exist.

### 2.2 Structure

| File | Area | Main sources |
|---|---|---|
| `00-principles.md` | The invariants: the IR is the truth; only the engine writes it; `generated/` is never hand-edited; determinism; no default for a person; secrets out of the repository; packs hold platform knowledge; no roles; one green light; reads write nothing; everything resumes; exit codes 0–5 | `CLAUDE.md`, sherpa.md §1, P-A…P-G, 0178–0189 |
| `01-records.md` | The project folder, every record and log, IDs (UUIDv7), hashing, the lock, atomic writes, retention (`gc`) | sherpa.md §2, S1-04, S6-04, S6-08 |
| `02-ir.md` | IR format 1.0: common elements, domain, port, feature, composition, profiles, versions, the ladder L0–L4 | sherpa.md §3, `inputs/schemas/` |
| `03-expressions.md` | The CEL profile and the IR type system | 0005, 0006, cel-spec |
| `04-semantics.md` | The reference interpreter, scenarios, vectors, walks, mutants, view trees, stored oracles | 0004, 0007, 0013, 0050, 0026, 0100 |
| `05-interview-brief.md` | Two phases, review and ready, proposals, amendments, the meter, the shallow-question rule, the brief and its chain, G1 | CR-1 §2–§5, §7; 0172, 0081 |
| `06-ir-writing.md` | Writer, pre-flight clarification, harmonise, reviser, scenario writer, recorded operations | CR-1 §6; 0019, 0047, 0048, 0056 |
| `07-gates.md` | G1–G5 layers, judges, findings as questions, sampled verdict records, the evaluator, the policy in shadow, packets | sherpa.md §5; 0183–0189; S3-05, S4-08, S4-11 |
| `08-flows.md` | Flow A and B, phases, `status` and `next`, acts, the green light, staging and apply, failures after it, park, resume, close, rebase, worktrees, hand code, cross-platform proposal, refactor flow | sherpa.md §6; 0170, 0171, 0180–0189; S1, S2 reports |
| `09-generation.md` | Units, keys, the lock file, drift, the repair loop, cold proof, replay | sherpa.md §7; 0020, 0021, 0035, 0045, 0071 |
| `10-packs.md` | Pack format 1.0: manifest, templates, recipes (no scripts), rules, skills, settings | `docs/packs.md`, 0024, 0141 |
| `11-models.md` | Roles, tiers, providers, the runner, the call cache, run logs, redaction, cost, parallel calls, transcript trimming | sherpa.md §4; 0014, 0018, 0040; S4-12, S6-01, S6-06 |
| `12-eval.md` | G0: fingerprint groups, case kinds, the scripted developer, acceptance, the canary | sherpa.md §10; CR-1 §8; 0032, 0070 |
| `13-targets-release.md` | Settings and secrets, signing and acts, release record, G5, app and library delivery | sherpa.md §8; 0141–0157, 0179 |
| `14-protocol.md` | Methods, events, errors, exits, the server, the CLI grammar | sherpa.md §9; 0120–0125; S6-05 |
| `15-diagrams.md` | The UML model and its mappings | §7 below |
| `16-reference-app.md` | The reference app's brief, developer script and end-to-end scenarios | §4.4 below |

### 2.3 Review

The spec is reviewed in **four packages**, each a stop before the code of its area starts:

| Package | Files | Before |
|---|---|---|
| SP-A | 00, 01, 02, 03, 04, 16 (the app's brief only) | M1–M3 |
| SP-B | 09, 10, 11 | M4–M5 |
| SP-C | 05, 06, 07, 08, 12, 13 | M6–M8 |
| SP-D | 14, 15, 16 (scenarios) | M9–M10 |

Each package comes with a two-page summary: the rules that differ from the old engine, the open questions, and the acceptance scenarios by title. The owner answers in the file; an unanswered question blocks only the rules that depend on it. A rule found wrong during implementation is changed in the spec first, with a dated note, and shown at the next stop.

---

## 3. Target architecture

### 3.1 Workspace and crates

One Cargo workspace at the root. Edges point downward only; a `cargo metadata` test refuses an upward edge.

| Layer | Crate | Responsibility |
|---|---|---|
| 0 | `sherpa-base` | `Hash`, canonical JSON (RFC 8785), IDs (UUIDv7), `Timestamp`, `Clock` and `IdSource` traits, `Span`, `Diagnostic`, `RuleId`, the message catalogue |
| 1 | `sherpa-text` | YAML reading with spans, the deterministic YAML writer, JSON Pointer helpers |
| 1 | `sherpa-expr` | The CEL profile: parse, type-check against IR types, evaluate |
| 1 | `sherpa-store` | The map of `.sherpa/`, atomic writes, JSONL logs, the writer lock, the apply journal, `gc` |
| 1 | `sherpa-tools` | `ToolRunner`: subprocesses, scripted tools, the exec log |
| 2 | `sherpa-ir` | The typed IR, generated schemas, loading, linking, checks, versions, recorded operations, refactorings, the trace matrix |
| 2 | `sherpa-sem` | Reference interpreter, vectors, walks, mutants, view trees, stored oracles |
| 2 | `sherpa-uml` | Diagram model, mappers, PlantUML and Mermaid text (§7) |
| 2 | `sherpa-pack` | Pack format, templates, recipes, settings resolution |
| 2 | `sherpa-model` | Roles, tiers, providers, runner, cache, run log, redaction, cost |
| 2 | `sherpa-sign` | Acts, optional SSH signatures |
| 3 | `sherpa-engine` | Modules `spec`, `gates`, `flow`, `generate`, `hand`, `release`, `eval`; the use cases over a `Ctx` |
| 4 | `sherpa-protocol` | The method table, wire types, events, errors, exits. Depends on `serde` and the public types of layers 0–2 only. The IDE depends on it. |
| 5 | `sherpa-server` | Transports, write queue, cancellation, watcher |
| 6 | `sherpa-cli` | The `sherpa` binary; `sherpa serve` starts the server (amended 2026-12-18 at M9: spec 14 FS-PROTO-13 and FS-PROTO-16 make the binary start the server, so the CLI ranks above it; the server never depends on the CLI) |
| dev | `sherpa-testkit`, `xtask` | Stand-ins, the scripted developer, failpoints, generators (`protocol`, `ir-reference`, `trace`, `ci`) |

### 3.2 The IR: redesigned as format 1.0, with today's concepts as input

**Recommendation: keep the concepts, redefine the format.** The concepts carry about 190 decisions and are functionality: four kinds (domain, port, feature, composition); elements with `id`, `title`, `origin`; total state machines; use cases as steps; screens with a semantic view and a view-state machine; scenarios; port contracts; wiring; the ladder; profiles. The format is free (decision 3), so it is redefined where the old one was shaped by its tooling:

- **Rust types are the source of truth.** `sherpa-ir` defines serde structs and enums. The JSON Schemas are **generated** from them (a schema-derive crate such as `schemars`) into `schemas/ir/` and checked in; `cargo xtask ir-reference` writes `docs/ir-reference.md` from them. Types and schemas cannot drift.
- **Sum types are tagged.** A use-case step is `{check: …}`, `{let: …}`, `{call: …}`, `{apply: …}` or `{return: …}` as an externally tagged enum, never five optional keys. Type references are parsed once into `TypeExpr`.
- **Built in from the start:** a port error's `effect: none | partial | unknown` (S4-06); `origin` as a list of typed references to brief entries (R-n, A-n) and decisions, which the trace matrix reads (S5-04); UUIDv7 for record IDs (S6-08); the brief's `architecture` section with A-n entries (CR-1.4).
- **IR files are engine-emitted, always.** No person edits the IR (T9), and models return structured JSON. So an IR file is the canonical emission of its model: fixed key order, fixed quoting, no comments. This removes the need for a comment-preserving YAML editor altogether.
- **Recorded operations are RFC 6902 JSON Patches** on the file's data, with `from` and `to` hashes of the data. `ir/hand-edited` fires when a draft's data hash is not the end of its chain, or its bytes are not the canonical emission.

**Loading pipeline** (each stage total):

```
bytes ─read─▶ Source { text, tree with spans, syntax diagnostics }
      ─validate─▶ diagnostics "schema/<keyword>" at JSON Pointer → Span
      ─deserialize─▶ IrFile { header, body: Domain | Port | Feature | Composition }
      ─link─▶ Project (immutable snapshot, SymbolIndex)
      ─check─▶ Vec<Diagnostic>
```

A file that fails to parse or validate yields located diagnostics and does not enter the `Project`, as the specification's rule for invalid files will say (the old engine did the same, `workspace.ts:117-121`, read for the "what"). Deserialization of a schema-valid file cannot fail; that is a property test.

### 3.3 Errors

- `thiserror` enums per crate. No `String` errors; `unwrap` and `expect` denied by lint in library crates.
- `EngineError` carries its exit: `Failed` 1, `Usage` 2, `Waiting { reason, questions }` 3, `Paused | Locked | Cancelled` 4, `Refused { rule } | Stopped { code } | Conflict` 5.
- Diagnostics are data. A check returns `Vec<Diagnostic>`; `Err` means the operation could not run.
- `anyhow` only in `main` and `xtask`.
- Every text a person reads is in one catalogue in `sherpa-base`, keyed by `RuleId` or message ID, with typed parameters. Tests assert on IDs and parameters, and snapshot the catalogue once.

### 3.4 Ownership and incremental work

- `Project` is an immutable snapshot: `Vec<Arc<IrFile>>` and an index from `(IrId, LocalId)` to positions. References between files are IDs, so there is no `Rc<RefCell>`.
- A change produces a new file and a new snapshot; unchanged files are shared by `Arc`.
- **Incremental checks are designed in (S6-07):** per-file results of read, validate and check are memoised by content hash, in memory for the server and under `.sherpa/cache/checks/` across processes; a file's result is invalidated with its dependencies through the link graph. Acceptance is the old item's: a repeated check of an unchanged 25-feature project costs under 10 % of the first.
- Compiled expressions and regular expressions are cached per `Project`.

### 3.5 Sync, async and traits

- Layers 0–2 are synchronous and mostly pure. `sherpa-engine` use cases are synchronous functions over `&Ctx`.
- tokio exists at three edges: model providers, tool subprocesses, the server. The binary owns the runtime.
- **Parallel model calls are designed in (S6-01):** `ModelRunner::call_many` runs requests with bounded concurrency (`limits.parallelCalls`) and returns in request order, so run logs and results are those of a sequential run.
- Cancellation is a `CancellationToken` in `Ctx`, honoured between the parts of a step and by both runners.

```rust
pub trait Provider: Send + Sync {
    fn id(&self) -> &str;
    fn capabilities(&self) -> Capabilities;
    async fn call(&self, call: ProviderCall) -> Result<ProviderResult, ProviderError>;
}
pub trait ToolRunner: Send + Sync {
    fn run(&self, call: &ToolCall, cancel: &CancellationToken) -> Result<ToolOutcome, ToolError>;
}
pub trait Clock: Send + Sync { fn now(&self) -> Timestamp; }
pub trait IdSource: Send + Sync { fn next(&self) -> Uuid; }
pub trait Judge { fn id(&self) -> JudgeId; fn tier(&self) -> Tier;
                  fn judge(&self, ctx: &Ctx, subject: &Subject) -> Result<Vec<Finding>, EngineError>; }
pub trait QuestionSource { fn open(&self, p: &Project, f: &Flow) -> Vec<Question>; }
```

- **Providers:** `claude-code` (headless `claude -p`, the subscription), `anthropic`, `openai-compatible`, `Scripted`, `Recorded`. Tests use only the last two and a fake `claude` binary.
- **`Judge`** makes every model check uniform: the verifier's checks, the probe, the high-risk reviewer, the blind-scenario judge (S4-01), the intent judge (S4-02), the harmonise cross-reference check, the evaluator (S4-11). Each declares a tier and returns findings with verified evidence.
- **`QuestionSource`** is how "everything doubtful goes to a person" is one mechanism: interviewer, architect proposals, IR-writer clarification, harmonise, reviser, judges, diff reader, divergences, failures after the green light, hand code, the evaluator, the cross-platform proposal.
- **Packs are data, not a trait** (§3.9). A CI test greps the engine crates for platform words and fails on a hit.

### 3.6 Text: YAML, Unicode, positions

- **YAML reading:** a maintained Rust YAML parser that reports positions (candidate: `saphyr-parser`, which the IDE already uses in `ide/crates/ide-core/src/yaml.rs`). sherpa builds its own small tree with spans on top, refuses duplicate keys, anchors, aliases and multiple documents as rules of its own, and reads YAML 1.2 core scalars.
- **YAML writing:** sherpa's own writer, about 300 lines: block style, a fixed quoting rule, literal blocks for multi-line text. One property: read(write(v)) = v.
- **Human-edited files stay human-only.** `.sherpa/config.yaml` and team rules are read, never rewritten. Values the engine sets (`target link`) go to an engine-owned file, `.sherpa/settings.yaml`. No comment-preserving editing is needed anywhere.
- **Unicode, chosen deliberately:**
  - all text is UTF-8;
  - a string's length, in checks and in expressions, is its number of Unicode scalar values, as cel-spec defines `size`;
  - every observable sort is by scalar value, which is UTF-8 byte order; no locale;
  - identifiers are ASCII by schema;
  - a `Pos` on the wire is `{byte, line, column}` with `column` in scalar values, plus `utf16` for clients that need it;
  - a token estimate is `ceil(scalars / 4)`, documented as an estimate; real counts come from the provider's usage.

### 3.7 Expressions: CEL by the specification

**Choice:** a cel-spec implementation from crates.io for parsing and evaluation (candidate: the `cel` crate, formerly `cel-interpreter`, with `cel-parser`), plus **sherpa's own type checker** over its syntax tree, in `sherpa-expr`. The checker is needed whatever the library: it checks an expression against IR types (primitives, `unit`, `list<T>`, `map<K,V>`, named entity, value and enum types), which no CEL library knows. An alternative library with a built-in checker is compared in the M0 spike.

Semantic consequences, written into `03-expressions.md` as the profile:

| Topic | Under cel-spec |
|---|---|
| Numbers | `int` is 64-bit and overflow is an error; `uint` exists; no implicit conversion in arithmetic; comparisons across numeric types follow the spec |
| Strings | `size`, `substring`, indexes count code points |
| `matches` | RE2 syntax: no lookaround, no backreferences. Deliberate: linear time, safe on model-written patterns |
| Time | `timestamp` and `duration` per the spec; wire forms RFC 3339 UTC and seconds with `s`; no local-time getter without an explicit zone |
| Maps | Unordered in the spec. **Rule of the profile:** a comprehension over a map that produces a list (`map`, `filter`) is refused by the checker unless the result is immediately order-insensitive; map values are canonicalised with sorted keys at every boundary. If the library iterates a hash map, this rule is what keeps vectors deterministic |
| Macros | `has`, `all`, `exists`, `exists_one`, `map`, `filter`; no extension the profile does not list |
| Errors | Typed (`ExprError { kind, span }`); texts from the catalogue |

A conformance run of the cel-spec test data for the profile's subset is part of CI (`cargo xtask cel-conformance`).

### 3.8 Schemas, hashing, IDs

- **JSON Schema:** the `jsonschema` crate validates IR files, records, pack manifests and model structured outputs against the generated schemas. A diagnostic is `schema/<keyword>` at the instance's JSON Pointer, mapped to a span. The error set and order are whatever the crate gives; tests assert rule and location, never a full list order.
- **Canonical JSON:** RFC 8785 (JCS), by a crate or about 150 lines of our own on a shortest-round-trip float formatter. Consequences: numbers are IEEE doubles, so **an integer outside ±2⁵³ is refused in hashed data**; object keys sort by UTF-16 code units, because the RFC says so. Hash = SHA-256, written `sha256:<hex>`.
- **Domain separation:** every hashed value is a typed struct with a `purpose` tag (`"unit-key/1"`, `"packet/1"`, `"ir-content/1"`, …), so two different things can never share a hash by accident, and a format change is a visible tag change.
- **IDs:** UUIDv7 for flows, decisions, findings and questions, written `CH-<uuid>`, `D-<uuid>`; a title is always shown beside an ID. Under `SHERPA_SEED` the `IdSource` is seeded, and under `--now` the clock stands still.

### 3.9 Packs without Node

Pack format 1.0 is new. All platform knowledge stays in the pack; the engine gains three generic mechanisms and no platform word.

- **Manifest** (`pack.yaml`, typed `PackManifest`): target, version (part of every unit key), type names, reserved words, units, lowering rules per profile, adapter commands, `read` rules for tool output, settings, dependencies allowlist, architecture rules, view-test hosting.
- **Templates** in a maintained template language (candidate: `minijinja`, Jinja syntax). The scope a template sees is a documented, typed projection of the IR (`TemplateScope`), serialized to the template engine. Naming filters (`pascal`, `camel`, `escape`) are generic and driven by the pack's data.
- **Recipes replace scripts.** What the 12 `.mjs` scripts did (read declared values from a built app, package, launch, build a library, check a registry, check signing material) becomes declarative steps in the manifest:

```yaml
recipes:
  declared:
    steps:
      - run: [plutil, -convert, json, -o, "-", "{app}/Info.plist"]
        capture: {as: info, parse: json}
      - emit: {bundleId: "info.CFBundleIdentifier", version: "info.CFBundleShortVersionString"}
      - require: "info.MinimumOSVersion != ''"
```

  The engine provides the generic parts: run a program with no shell, capture and parse (`json`, `plist`, `xml`, `lines`, `regex`), evaluate CEL over captured values for `emit`, `require` and `when`, loop over a list. A recipe names tools and keys; the engine names none. If a step ever needs real code, the pack ships a POSIX shell script run as a program; no interpreter is bundled.
- This **supersedes OD-22** (`sherpa pack-tool` in Rust inside the engine), which would have put `plutil` and `xcodebuild` knowledge into the engine (Q5).
- The iOS and Android packs are rewritten in M4 from the inputs: the Swift and Kotlin in the old templates is reused as text where it is still right; every template is re-expressed in the new language against the new scope.

### 3.10 Records, the lock, the apply, resumability

- **Committed records** (reviewed in git, P-C) are YAML written by the canonical writer: briefs and interview links, decisions, findings, verdict records, approvals, flows, release records, the trace matrix export.
- **Machine files** (ignored): the call cache, run logs, check cache, staging copies.
- **Gate inputs come only from committed records (S5-05).** A clean clone computes the same gate results as the machine that ran them.
- **Verdict records are designed in (S3-05, S4-08):** `.sherpa/verdicts/<gate>-<subject>-<hash12>.yaml` holds each sample's findings and the aggregated verdict, keyed by the subject's hash, the judge's fingerprint and the sample count. Any machine replays it with zero calls. Every layer result says `deterministic`, `sampled (k/n)`, `replayed` or `tool (flaky ×m)`.
- **One writer:** the advisory lock of §1.3, taken per write call. A second writer gets exit 4 with the holder named.
- **Transactional apply:** everything after the green light runs in a staging copy made once (S6-03: build caches linked, not copied). The differing files are placed beside the project, a journal is written whole, then files are renamed into place. A process that dies before the journal leaves the project untouched; one that dies after it is finished by the next writer.
- **Crash-resumable steps:** a flow step is marked `running` in the flow record before its work and cleared after. A step found `running` runs again; model calls already answered come from the cache, so a resumed step costs nothing twice. Failpoints sit at every model call and every write.
- **`gc` is designed in (S6-04):** `gc.plan` reads what would go; `gc` removes cache entries past age or size limits and rotates run logs; it never touches a committed record.

### 3.11 Flows and the interview, with CR-1 native

`status` is a pure function: `fn status(&Project, &Flow, Timestamp) -> FlowStatus { phase, step, next, waiting, meter, topics }`. `next` runs exactly one machine step. Acts are typed and bound to the hash of what the person saw.

**The spine** (flow B inserts `diff` and `backport` before `ir`):

```
interview(functional) → interview(architecture | proposals) → ir(clarify ⇄ harmonise → write)
  → verify, G2 (judges' findings as questions) → green light
  → [freeze → generate all targets → G3] in staging → apply → G4 → done
```

**CR-1, as built:**
- A brief is a **chain of typed links**: `functional`, `architecture`, `clarify`, `amendment`. Turn numbers run through the chain.
- **No cap exists** on questions, phases, clarifications or harmonise passes, and no budget on money or tokens (CR-1 OQ-3). Model-only repair loops keep their bounds and end in a wait for a person.
- **The meter** per phase (questions, answers, turns, minutes, tokens of the last call, cost at config prices, marked notional on the subscription) and the **topic map** (settled, open, untouched) are in `flow.status`, in progress events and in every phase packet. Neither enters a prompt.
- **The shallow-question rule** is a program over labels the interviewer returns (`topic`, `settled`, `propose`): coverage must hold, plus low novelty, redundancy or the model's flag; a cool-down prevents nagging. It shows a banner; it never ends a phase.
- **Acts:** `flow.review`, `flow.ready {phase, packet, then}`, `flow.propose`, `flow.accept`, `flow.amend`, `flow.briefDiff` (a read). `flow.ready architecture` **is** the brief confirmation. A functional ready without `then` (`interview | propose | unchanged`) is exit 2; an act on a stale packet is exit 5.
- **Proposals** by the `architect` role: per topic, options in a canonical order with consequence and downside, the proposed one marked, checked by program (pack-expressible, not contradicting the brief, language rules). **High-risk proposals are named one by one in the accept act.** A free-text change is interviewed.
- **Clarification during the IR:** a pre-flight call returns questions and no files; a kind may return questions instead of files. A program filters, merges and orders the asks. Answers form a `clarify` link, merged by program.
- **Harmonise** is G1 in a second mode after every merge: program checks, the contradictions check with three sampled verdicts, and the cross-reference judge with quotes verified by program. Findings become questions; nothing is rewritten silently. The confirmation is **carried** to the new brief hash along verified links.
- **Drafts that cite a changed entry are rewritten**, found through the trace matrix; other kinds stay byte for byte.
- **Incremental flows** run both phases; `--then unchanged` records that a feature changes no architecture.
- **Dependencies pulled in:** tiers (S4-12) so the harmonise judge runs on a different tier from the writer; sampled verdict records (S4-08); the trace matrix (S5-04); transcript trimming in agent loops (S6-06).

**Unchanged flow decisions**, each a rule in `08-flows.md`: one green light per attempt; judges' findings and failures after the green light are questions; the evaluator must not be the model that wrote the IR and gates the proposal of the green light; the cross-platform proposal comes before a platform-only exception; `close` reverts the drafts and `park` is a resumable state; hand code a model would rewrite becomes a question (keep, accept, adapt); a rename is a spec flow the engine applies with no model; release (G5) keeps its own act; signing is opt-in per project.

### 3.12 Model layer

- **Roles and tiers (S4-12, designed in):** config maps `tiers: {top, balanced, low}` to `{provider, model, effort}`; each role declares a default tier; a project may override per gate. The engine refuses a config where the evaluator's model is the IR writer's or reviser's, unless the project says why.
- **Determinism:** a call's cache key is the hash of model, label and prompt. Labels are fixed from IDs, turn numbers and hashes. Unchanged inputs mean zero calls. **Slice-level keys (S6-02's cache part) are designed in:** a judge's prompt holds the element and its closure, not whole files, so an edit elsewhere does not invalidate it.
- **Redaction (S6-09):** a refusal carries `leaks: [{kind, location}]`; a per-project allowlist of public addresses.
- **Run log:** typed entries; the source of the meter and of `progress` events. Review counts and stops that gates read are also written to committed records.

### 3.13 Protocol, server, CLI

- `sherpa-protocol` declares each method once: `trait Method { const NAME; const READS; const LONG; const SIGNS; const BASE; type Params; type Result; }`. From the table come `rpc.describe`, the CLI grammar and usage text, and `docs/protocol.md`.
- **Events are an enum with `seq` from the start (S6-05):** `Flow { id, phase, step, waiting }`, `Stage`, `Progress`, `Finding`, `Approval`, `Waiting`, `Workspace`, `Inbox`, `Release`, `Log`. `rpc.since {seq}` replays after a reconnect. `log` and `progress` are coalesced past a per-subscriber threshold.
- **Server:** stdio and WebSocket (token, origin and loopback checks); `rpc.hello` first; reads answered from a snapshot while a write runs; one write queue; per-call cancel; `base` conflicts; a signing call from another machine refused; key material in a parameter refused.
  - *Amended 2026-12-18 (M9, decision 0210; spec 14 Q-PROTO-3, Q-PROTO-5):* the server is local only: standard input and output, or a Unix file socket at mode 0600 in a 0700 folder (`.sherpa/run/`), same user only by peer credentials; no WebSocket, no TCP port, no token, origin or loopback checks, and so no signing call from another machine to refuse. Reads answer from disk, crash-consistent, not from an in-memory snapshot. The method table is a `const` table of `Method` records rather than a trait per method.
- **CLI:** every method has a command; `--json` everywhere; `--now`, `SHERPA_SEED`, `SHERPA_RECORDING`, `SHERPA_TOOLS` for tests.
- **Logging:** `tracing` to stderr or a machine file, never stdout.

---

## 4. Testing without any oracle

### 4.1 Layers of proof

| Layer | What | Where |
|---|---|---|
| Spec acceptance tests | One test per acceptance scenario, named after it, annotated with its rule ID | `crates/*/tests/`, traced by `cargo xtask trace` |
| Unit tests | Pure code: canonical JSON against the RFC 8785 test vectors, the YAML writer, the checker, the interpreter | beside the code |
| Property tests (`proptest`) | §4.2 | per crate |
| Conformance | cel-spec test data for the profile; JSON Schema validity of every generated schema | `xtask` |
| Crash tests | §4.3 | `sherpa-engine/tests/resume/` |
| End-to-end scenarios | §4.4, on the reference app | `sherpa-engine/tests/e2e/`, through the CLI and through JSON-RPC |
| Snapshot tests (`insta`) | Packets, prompts as assembled, usage text, generated files of the reference app, diagrams | reviewed at stops |

No test calls a real model. Model answers come from `Scripted` and `Recorded` providers; Xcode and Gradle are answered from tool recordings.

### 4.2 Properties

- **Formats:** read(write(v)) = v for YAML; every schema-valid document deserializes and re-serializes to the same data; canonical JSON is idempotent and insensitive to key order.
- **Operations:** applying a recorded chain to its start reproduces every `to` hash; any byte change outside the engine is detected.
- **Semantics:** every machine is total; the interpreter is deterministic; a walk with a seed is reproducible; a mutant that changes behaviour is killed by at least one vector or reported.
- **Determinism:** any command run twice on equal copies writes equal bytes; with unchanged inputs the call log is empty and `git status` is clean.
- **Reads write nothing:** a file-system snapshot before and after every `READS` method is identical.
- **Flows:** for any interleaving of acts, `status` never offers a step while a person must act; exactly one approval record exists per attempt; an act bound to a stale hash is refused.
- **Apply:** for any kill point, the project equals either the state before or the state after, never a mix.
- **Lock:** two writers never both hold it; a killed holder never blocks.
- **Diagrams:** IDs are stable under unrelated edits; every span lies inside its file.

### 4.3 Crash and failpoint tests

A failpoint at every model call, tool run and file write of every step. For each long scenario of §4.4, the test kills at each failpoint in turn, runs `flow next` again, and asserts the final records equal those of the uninterrupted run. One test kills a real child `sherpa` process with SIGKILL while it serves a flow step.

### 4.4 The reference app

**Proposal: "Lend"**, an app to track things lent to friends. It is small and still forces every part of the engine and of CR-1:

| Need | What in Lend provides it |
|---|---|
| A domain lifecycle | A loan: lent → due → returned or lost |
| A port with failure and timeout | The loan store; a save that times out and says what it left (`effect`) |
| An optional port | Reminders through the platform's notifications |
| A platform capability and personal data (high-risk proposal) | Picking a friend from the device's contacts |
| An architecture choice with consequences | Loans on this device only, or kept on a server (sync, sign-in: high-risk) |
| Two features and a composition | Loans; Friends; one shared store wired at app scope |
| Navigation of each kind | Push to a detail, a modal to add, back, an exit |
| Strings in two languages, a motion profile, a neutral hook, hand code | As elements of the features |

**How it is produced without a real model:**
1. `16-reference-app.md` holds the app's request, the **scripted developer** (CR-1 §8: `facts`, `deep`, `unknown` by topic) and the expected brief.
2. The implementing session **authors** the model answers as a recording keyed by label: interviewer questions with their labels, the functional and architecture briefs, proposals, IR files per kind, clarification asks, scenario sets, judge verdicts, and the Swift and Kotlin of every model-written unit. Authoring is ordinary writing; no engine model call happens.
3. The engine then runs the creation flow end to end against that recording, in a temporary folder. `examples/lend/` is the committed result.
4. **Tool recordings** for Xcode and Gradle are captured once on the owner's Mac by a shadow run (real tools, no model, `SHERPA_TOOLS` in record mode) and committed. CI replays them. The shadow run is also the proof that the authored Swift and Kotlin compile and pass their tests.

**One real-model run: recommended, exactly once, at the end (Q3).** It is the same run CR-1 already grants (OQ-5): G0 acceptance of every prompt, plus one cold creation of Lend that is recorded. The realistic recording then replaces the authored one in the end-to-end tests if it passes every gate. Until that run, every role is blocked for real use.

**End-to-end scenarios**, each through the CLI and again through JSON-RPC:

| ID | Scenario |
|---|---|
| E01 | Create Lend: functional interview, proposal banner, review, ready `--then propose`, accept with the high-risk proposals named, pre-flight clarification, harmonise, write, G2 with one judge question, green light, both targets, G3, G4 |
| E02 | Create with the architecture interviewed instead of proposed; one amendment before `write` |
| E03 | New feature, `--then unchanged`; the writer then needs a new port and asks; harmonise finds a conflict and asks |
| E04 | A typed intent on a frozen IR (flow A) |
| E05 | A rename as a spec flow, no model call |
| E06 | Flow B: an edit under `generated/ios`, backport, cross-platform proposal accepted, Android regenerated |
| E07 | Flow B ending platform-only: exception packet, park, resume, decide |
| E08 | A build failure after the green light becomes a question; a second green light |
| E09 | Hand code: adopt, then a regeneration that would rewrite it (keep, accept, adapt) |
| E10 | Release: settings, a secret as a reference, G5, the release act; library delivery |
| E11 | `signing: ssh` on a copy with a throwaway key |
| E12 | Replay: a clean clone regenerates with zero calls and zero diff; a hand edit is drift |
| E13 | Two processes write at once; a read during a long write |
| E14 | E01, E03 and E06 under every failpoint (§4.3) |
| E15 | A second machine replays every sampled verdict with zero calls |

### 4.5 G0

New cases for Lend, scored by program: CR-1 §8's twelve (with `lend-` names), plus writer, reviser, risk, probe, repair, diff-reader and scenario-writer cases re-authored from `docs/rewrite/inputs/evals/`. In tests they run on stand-ins, good and bad. The fingerprint covers prompts, packs, schemas, profiles, cases, tiers and prompt assembly.

### 4.6 CI

macOS is the reference, Ubuntu a signal (OD-13): `fmt`, `clippy -D warnings`, `nextest`, `deny`, `xtask trace`, `xtask protocol --check`, `xtask ir-reference --check`, `xtask cel-conformance`, and the sample job (`ir check`, `drift`, `replay` on `examples/lend` in a second clone). No job installs Node.

---

## 5. Milestones

A session-day is one full agent session; no calendar date follows. Every milestone ends with a report in `docs/rewrite/reports/`, `cargo xtask ci` green, and zero model calls unless stated.

| # | Scope | Acceptance | Owner stop | Days | Confidence |
|---|---|---|---|---|---|
| **M0** Reset and spikes | The first commit (§1.2); workspace skeleton; decisions 0206+ (strategy, architecture); spikes: CEL library and checker, YAML parser spans, `jsonschema` diagnostics, JCS, template engine, SSH verification, `flock` | Spike report with a choice per library and its measured limits; empty workspace builds; CI runs | **Yes:** Q1–Q10; library choices | 3–4 | high |
| **SP-A** | Spec files 00–04 and Lend's brief | — | **Yes: spec review** | 5–6 | medium |
| **M1** Foundations | `sherpa-base`, `sherpa-text`, `sherpa-store`, `sherpa-tools` | RFC 8785 vectors pass; YAML properties; lock and atomic-write tests; scripted tools | no | 5–6 | high |
| **M2** IR 1.0 | `sherpa-expr` (profile, checker); `sherpa-ir` (types, generated schemas, link, checks incl. S4-03 mutants on changed elements and S4-05 composition checks, versions, operations, refactorings, trace matrix); `ir check`, `ir refs`, `ir replay` | Every rule of 02–03 traced to a test; cel-conformance subset; Lend's eight IR files (authored fixtures, Q-APP-1) check clean; seeded defects each raise their rule; repeated check under 10 % | no | 10–12 | medium |
| **M3** Semantics and diagrams | `sherpa-sem`; Markdown view (complete by construction, S4-09); `sherpa-uml` | Rules of 04 traced; vectors and walks reproducible; mutation score reported; golden diagrams for Lend | no | 7–8 | medium |
| **M3+** Mutation-guided proposals (owner, 2026-12-16) | Proposed scenarios for survivors (FS-SEM-49…53); aimed runs (54); engine-proven equivalence (55); greedy, ranked proposals (56); parallel runs and a verdict cache (57); the scale measurement (58) | Lend kills ≥ 97% of its mutants with no person's declaration; a feature 10× Lend's size checked by `fs_sem_58_scale` (on demand, not in CI) | no | 4–6 | medium |
| **SP-B** | Spec files 09–11 | — | **Yes: spec review** | 3–4 | medium |
| **M4** Packs and generation | Pack format 1.0, templates, recipes; **the iOS and Android packs rewritten**; plan, unit keys, lock, drift, repair loop, cold proof, replay | Template-written files of Lend snapshot-reviewed; recipes run against tool recordings; drift and replay rules traced; no `.mjs`, no `{node}` | **Yes: shadow run 1** (real Xcode and Gradle on the template-written part) | 10–12 | medium-low |
| **M5** Model layer | `sherpa-model`: roles, tiers, three providers, runner, cache, verdict records, `call_many`, trimming, redaction, run log, cost | Rules of 11 traced; mock HTTP server and fake `claude`; second machine replays verdicts; parallel equals sequential | no | 5–6 | medium |
| **SP-C** | Spec files 05–08, 12, 13 | — | **Yes: spec review** (the largest) | 6–8 | medium |
| **M6** Interview and brief | Links, the two interviewers, meter, topic map, shallow rule, review and ready, architect proposals, accept, amend, brief writer and merge, brief diff, G1 and harmonise, writer with clarification, reviser, scenario writer | Rules of 05–06 traced; the scripted developer drives E01's first half and E02's; CR-1's twelve G0 cases run on stand-ins | no | 11–13 | medium-low |
| **M7** Gates | G2–G5 layers; the `Judge`s incl. blind-scenario and intent judges; findings as questions; evaluator; policy in shadow; packets and language rules; acts and signing; release, delivery, library | Rules of 07 and 13 traced; a judge finding becomes a question and closes; the same-model evaluator config is refused | no | 9–11 | medium |
| **M8** Flows | The driver; flow A and B; green light; staging and apply; failures after it; park, resume, close, rebase, worktree; hand code; backport loop; cross-platform proposal; refactor flow; the failpoint harness | Rules of 08 traced; E01–E09 pass on the authored recording; E14 passes; one approval per attempt | **Waived (0210): reviewed before M10** | 11–13 | medium-low |
| **SP-D** | Spec files 14–16 | — | **Waived (0210): reviewed with M8 and M9 before M10** | 2–3 | high |
| **M9** Protocol, server, CLI | `sherpa-protocol`, `sherpa-server`, `sherpa-cli`; `gc`; diagram and outline reads; generated docs | Rules of 14–15 traced; every e2e scenario also passes over JSON-RPC; `rpc.since` after a dropped connection; a read answers in under 200 ms during a long write | no | 6–7 | medium |
| **M10** The reference app | Lend committed; tool recordings from **shadow run 2**; E10–E13, E15; G0 cases complete | CI sample job green on a second clone; every scenario of §4.4 passes | **Go-ahead given for shadow run 2 (0210); reviewed in M10R** | 5–6 | medium |
| **M10R** Independent review (0211) | Parallel explorers, one per scope, read code, tests and reports against the specification; a cross-reference architect merges and verifies their findings; doubtful, controversial and better-practice findings go to the owner with a recommendation; then the fixes (§5.1) | Exit criteria of §5.1: every rule tested or withdrawn with a reason; every finding fixed with a test, answered by the owner, or rejected with a reason; `cargo xtask ci` green from a clean build | **Yes: the review packet (replaces 0210's stop before M11), then the fixes' report** | 4–7 + the fixes | medium-low |
| **M11** Acceptance | Starts only when M10R is closed. Docs rewritten (`docs/sherpa.md` in Italian, README, packs, protocol, IR reference, CLAUDE.md); **the one real run** (G0 on the subscription and one recorded cold creation of Lend) after the owner's go-ahead; final report | G0 accepted by the owner; the realistic recording passes E01 or its failures are filed as items; `git grep` for Node tooling is empty outside history | **Yes: go-ahead, then acceptance** | 4–5 + the run | medium |
| | **Total** | | 10 stops | **≈ 80–98, plus M10R** | low-medium |

**M3+ notes.** SP-C (08) adds the act that answers a file's proposals as one group, most useful first (FS-SEM-56); the IDE shows them at G2 (queued for Stream I). **Cross-feature behaviour (owner, 2026-12-16, built before M4):** an `exit` effect takes a feature exit (FS-IR-45); a composition's scenarios are journeys that follow its links across features (FS-IR-86, FS-SEM-59), with ports shared per wiring scope (FS-SEM-60); composition mutants (`retargetEntry`, `dropLink`, `retargetLink`) are killed by journeys (FS-SEM-61). This reverses the exit part of Q-SEM-3 and Q-IR-2; pushed port events stay out. M4 generates exits as navigation across features; the IDE's storyboard spans features (queued for Stream I).

**Re-plan trigger:** if M0–M4 with SP-A and SP-B exceed 50 session-days, the M4 report re-estimates the rest and the owner decides.

### 5.1 M10R: the independent review before acceptance (decision 0211)

**Why here.** After M10 everything the review needs exists: the committed reference app, the tool recordings of shadow run 2 and every end-to-end scenario. Before M11, because the one real run is spent on a reviewed engine, and the acceptance is given on it. The same agents wrote the specification, the code and the tests, so a wrong rule can be implemented and tested faithfully (risk G-9); M10R is the check by readers who did none of it.

**Rules for every reviewer.**
- A fresh session that wrote no part of what it reviews. It reads only its scope, so its attention stays on it.
- Read-only on the project: it changes no source, spec, test, record or fixture. It may build and run the tests of its scope; it never calls a real model and never runs a real Xcode or Gradle (`CLAUDE.md`).
- The specification is the reference, but not beyond question: a rule that is wrong, ambiguous or worse than common practice is a finding too.
- Every finding carries its evidence (rule ID, `file:line`, test name, command and output) and the reviewer's confidence. A suspicion without evidence is labelled as such.

**Phase 0, the inventory (program only).** `cargo xtask trace --list` and every report's "Deferred" and "Open" lists are collected into `docs/rewrite/review/inventory.md`: each rule without a test and each deferred item, with the milestone that claimed it and the scope that will review it. Nothing is left without a scope.

**Phase 1, the explorers, in parallel.** One explorer per scope; no explorer reads another's findings.

| Scope | Specification | Code and evidence |
|---|---|---|
| R1 Foundations and records | 01; principles 05, 06, 13–16 | `sherpa-base`, `sherpa-text`, `sherpa-store`, `sherpa-tools`; reports M0–M1 |
| R2 IR and expressions | 02, 03 | `sherpa-ir`, `sherpa-expr`, schemas; report M2 |
| R3 Semantics and diagrams | 04, 15 | `sherpa-sem`, `sherpa-uml`, goldens; report M3 |
| R4 Packs and generation | 09, 10; principles 04, 17, 20 | `sherpa-pack`, `packs/`, `sherpa-engine::generate`, snapshots, tool recordings; report M4 |
| R5 Models and G0 | 11, 12; principle 19 | `sherpa-model`, prompts, `sherpa-engine::eval`; reports M5–M6 |
| R6 Interview, brief, IR writing | 05, 06; principles 02, 07, 12 | `sherpa-brief`, `sherpa-engine::interview`, `::write`; report M6 |
| R7 Gates | 07 | `sherpa-engine::gate`; reports M6–M7 |
| R8 Flows | 08; principles 08, 09, 14 | `sherpa-engine::flow`, the failpoint harness; report M8 |
| R9 Targets, release, signing | 13; principles 10, 11 | `sherpa-sign`, `sherpa-engine::release`; report M7 |
| R10 Protocol, server, CLI | 14; principles 03, 18 | `sherpa-protocol`, `sherpa-server`, `sherpa-cli`; report M9 |
| R11 Reference app and end to end | 16; principle 01 | `examples/lend/`, the E01–E15 tests, the CI sample job; report M10 |

Each explorer answers, for every rule of its scope: is it built; does its acceptance test prove what the scenario says (not a weaker case); what the code does that no rule says; which deferred items of its scope are still open; where common practice for that kind of component (a parser, a lock, a cache, a protocol, a build integration) would do better. It writes `docs/rewrite/review/R<n>.md`, one finding per entry, each with a kind:

- **gap:** a rule not built, or built without a test that proves it;
- **divergence:** the code does something other than the rule;
- **weak test:** a test named after a rule that does not prove its acceptance;
- **spec defect:** a rule ambiguous, contradictory, untestable or missing;
- **untracked deferral:** work moved to "a later milestone" that no later milestone lists;
- **improvement:** a better practice, **including one that contradicts a decision already taken**.

**Phase 2, the cross-reference architect.** One fresh session, a senior software architect by role, reads the eleven files and the inventory, then the code where it must check. It:

1. verifies each finding (reproduced, or confirmed by reading) and rejects the false ones with a reason;
2. merges findings about the same thing seen from two scopes;
3. looks at the seams no single explorer sees: contracts between crates and areas, the principles across the whole engine, error and exit consistency, determinism and crash safety end to end, what the IDE contract (§7.6) will need;
4. sorts every confirmed finding into **fix** (the rule is clear and the fix changes no decision) or **owner question** (the fix needs a choice, is doubtful or controversial, changes a rule, or reverses or improves on a decision);
5. ranks them by severity and cost.

It writes `docs/rewrite/review/synthesis.md` and the **review packet** for the owner.

**Phase 3, the owner's stop.** Every owner question in the packet says what was found and where, its options, the recommended one and why, its cost, and which decision or rule it would change. **A better practice that contradicts an accepted decision is always asked, with a recommendation: it is never applied silently and never dropped silently.** The packet also lists the fixes the architect will make without a question, so the owner can move any of them into a question. This stop replaces the one before M11 of decision 0210: the readings of M8, SP-D, M9 and M10 are reviewed in it.

**Phase 4, the fixes.** In the order of the ranking. A fix that changes a rule changes the spec first, with a dated note; a reversed decision gets a new numbered decision file. Every fix has a test annotated with its rule. An owner answer of "later" names the milestone, or the item goes to `docs/followups.md` with the reason.

**Exit criteria.**
- Every rule of the specification has a test annotated with it, or is withdrawn with a reason.
- Every finding is closed: fixed with a test, answered by the owner, or rejected with a reason in `synthesis.md`.
- No deferral points to "a later milestone" without naming it (M11 or later) or an owner decision.
- `cargo xtask ci` passes from a clean build; E01–E15 pass.
- The M10R report lists what was found, what was fixed and what the owner decided.

---

## 6. How this reshapes `docs/followup/plan.md`

### 6.1 The new order

```
S0 → S1 → S2 (done, TypeScript, now history)
   → RW (this plan: M0…M11; absorbs S7, the S3–S6 build part, CR-1, S5-08's pack work)
   → IDE rewrite (replaces Stream I and Stream I-2)
   → Measure (the S3–S6 measure part, on the new engine and a new suite)
```

- **S7 (R0…R9)** is closed as "stopped at R3, superseded". Its go/no-go list, parity ledger, differential harness and cleanup inventory no longer apply.
- **Stream I** becomes the IDE rewrite; **Stream I-2** disappears, because CR-1 is in the engine before the IDE starts. The queue RQ-01…RQ-56 is replaced by the contract of §7.6; the old entries remain as a checklist of needs.
- **Measure after the IDE** keeps OD-33's order. The two are independent, so the owner may run them in either order or interleaved (Q9).
- **Retired:** OD-29 (order), OD-30 and OD-31 (nothing to be compatible with), OD-32 (no port to compare), OD-22 (replaced by recipes), OD-25…OD-28 (port mechanics), OD-4 and T3 (the Notes sample and `Q-1`), S5-08 (the Notes freeze).
- **Still in force:** P-A…P-G, OD-1, OD-2, OD-11 as amended (no cap), OD-13, OD-14 and OD-24 (GUIDs), OD-16…OD-21, OD-23 (the embedded sample is now Lend), OD-33's build/measure idea, T1, T2, T4…T9.

### 6.2 S3–S6: designed in, or measured later

| Item | Decision | Where |
|---|---|---|
| S3-05 committed verdict record | **In** | §3.10, M5 |
| S4-01 blind-scenario judge, S4-02 intent judge | **In**, as `Judge`s tested with stand-ins | M7 |
| S4-03 surviving mutants on changed elements block | **In** | M2–M3 |
| S4-04 boundary vectors from the brief | **Later** (a small grammar of statement shapes; its value is an experiment's question) | after RW |
| S4-05 composition checks | **In** | M2 |
| S4-06 port errors say what a failure leaves | **In**, a required field of IR 1.0 | M2 |
| S4-07 the reviewer reads what the probe reads | **In**, as prompt design | M7 |
| S4-08 sampled verdicts for G1 and G3; flaky tools | **In** | M5, M7 |
| S4-09 the Markdown view shows everything | **In**, by construction over the typed model | M3 |
| S4-11 the independent evaluator | **In** | M7 |
| S4-12 tiers | **In** | M5 |
| S5-04 evidence for a pass; trace matrix; injection case | **In** | M2, M7 |
| S5-05 gate inputs from committed records | **In** | §3.10 |
| S5-07 no budgets | **In** (none exists) | — |
| S6-01 parallel calls | **In** | M5 |
| S6-02 slice-level cache keys | **In**; `flow.plan` cost prediction **later** | M5 |
| S6-03 stage once, light copies | **In**; its timing is measured later | M8 |
| S6-04 `gc` | **In** | M9 |
| S6-05 `flow` event, `seq`, `rpc.since`, back-pressure | **In** | M9 |
| S6-06 transcript trimming | **In**; tokens per turn measured later | M5 |
| S6-07 incremental checks | **In** | §3.4, M2 |
| S6-08 GUID IDs | **In** | M1 |
| S6-09 redaction says where | **In** | M5 |
| S6-10 the IDE's engine follow-ups | **In**, through §7.6 | M9 |
| S3-01 E1, S3-02 E2, S4-10 (E3, E6, E7, E8), E10 | **Measure** | after the IDE |
| S5-01 suite growth, S5-02 intervals in reports, S5-03 E9 the confirmatory run | **Measure** | after the IDE |
| S5-06 the policy becomes the criterion | **Measure** (after E9); the policy stays in shadow and the green light is proposed conservatively until then | after the IDE |
| S5-07 cost runs, S4-08's stability canary, the full crash harness on real models | **Measure** | after the IDE |

One consequence the owner should know: **the blind suite at `~/Projects/sherpa-blind/` is written in the old IR format on Notes.** Its 40 cases cannot run on the new engine. S5-01 therefore commissions the whole suite anew for IR 1.0 (it was to grow to about 150 anyway), and every earlier measurement (M9, E0) stops being evidence about this engine.

---

## 7. The UML requirement

### 7.1 What it replaces

The old engine had seven ad hoc projections, and its `ir.graph` method returned only Mermaid text, which the IDE parsed back into nodes and edges (`ide/crates/ide-core/src/ir.rs:425`); the IDE also parsed YAML itself for the outline and storyboard (IDE follow-ups F-17, F-18, F-23). The new engine has no `ir.graph`. It has a typed diagram model in `sherpa-uml`, three read methods, and text exports. The Markdown view stays as the reading view.

### 7.2 Diagrams and their sources

Labels are neutral. Platform words appear only in the deployment diagram and come from pack manifests.

| # | UML diagram | Source in IR 1.0 | Mapping |
|---|---|---|---|
| D1 | Class | domain types, errors, events | A type → class with «entity», «value» or «enumeration»; fields → attributes; identity → `{id}`; invariants → a constraints compartment holding the expression; enum values → literals; errors → «error»; events → «signal». A field naming another type → composition (to a value) or association (to an entity), with multiplicity `1`, `0..1` for an optional field, `0..*` for a list, and a qualifier for a map. A type of another file → an imported class in a package frame. |
| D2 | Class (interface) | port | The port → «interface» with operations (`op(in: T): Out`); errors → «error» with a «raises» dependency from each operation, tagged with `effect`; events → «signal»; `optional`, owner → tagged values; capabilities and data use → a notes compartment. |
| D3 | State machine | domain lifecycles, a port's protocol machine, a screen's view-state | States; an initial pseudostate; final states for terminal ones; transitions labelled `event [guard] / effects`; entry actions; ignored events in an internal-transitions compartment with their reason. |
| D4 | Activity | a use case's steps | A partition for the use case and one per port called. `check` → decision with an edge to an «error» flow-final; `let` → action; `call` → call-operation action in the port's partition with one exception edge per mapped error; `apply` → send-event action; `return` → activity final. Pre- and postconditions → constraint notes. |
| D5 | Sequence | a scenario | Lifelines: person, screen, use case, each port. Messages from the interpreter's run of the scenario, computed in memory on request. A failing scenario is drawn up to the failing step with its diagnostic. |
| D6 | State machine «navigation» | a feature's navigation | Screens → states; entries → entry points; exits → exit points; routes → transitions labelled with id and kind. |
| D7 | Component | composition | The app → «subsystem»; features → «component»; each wiring → a provided interface on the port and a required one on each consumer, joined by an assembly connector tagged with its scope; the entry → a delegation; cross-feature navigation → «navigates» dependencies. |
| D8 | Deployment | composition, port implementations, delivery, pack manifests | One node per target, labelled from the pack; artifacts are the generated modules and each port's native module; a required port with no implementation on a target carries the gate's diagnostic. |
| D9 | Package | `requires` across files | One package per IR file with its kind and version; «import» dependencies labelled with alias and range. |
| D10 | Use case | features' use cases, entries, port owners, the brief | The feature is the system boundary; each use case a UML use case; the person as primary actor on use cases a screen triggers; third-party and platform port owners as secondary actors; a «trace» link to each brief entry in `origin`. No actor is invented: actors beyond these would need a brief field (Q8). |
| D11 | Trace (requirements-style, dependency diagram) | the trace matrix | Brief entries (R-n, A-n) → elements → scenarios → units, as «trace», «verify» and «derive» dependencies. This is `trace.matrix` drawn; cheap once S5-04 is in. |

### 7.3 The model (no geometry; layout is the client's)

```rust
pub struct Diagram {
    pub id: DiagramId,           // "lend.loans#activity/LendItem"
    pub kind: DiagramKind,       // class | state-machine | activity | sequence | navigation
                                 // | component | deployment | package | use-case | trace
    pub title: String,
    pub subject: Subject,        // { ir, version, element? }
    pub source: Vec<FileVersion>,// content hash of each file the spans point into
    pub nodes: Vec<Node>, pub edges: Vec<Edge>, pub groups: Vec<Group>,
    pub diagnostics: Vec<DiagramDiagnostic>,   // the engine's own, attached to node or edge IDs
    pub hash: Hash,
}
pub struct Node {
    pub id: NodeId, pub kind: NodeKind, pub name: String, pub title: Option<String>,
    pub stereotypes: Vec<Stereotype>, pub compartments: Vec<Compartment>,
    pub tags: Vec<Tag>,          // version, owner, scope, optional, rung, profile, effect
    pub group: Option<GroupId>, pub source: Option<SourceRef>, pub hash: Hash,
}
pub struct Compartment { pub kind: CompartmentKind, pub members: Vec<Member> }
pub struct Member { pub id: MemberId, pub name: String, pub type_ref: Option<String>,
                    pub params: Vec<Param>, pub multiplicity: Option<Multiplicity>,
                    pub text: Option<String>, pub source: Option<SourceRef> }
pub struct Edge {
    pub id: EdgeId, pub kind: EdgeKind,
    pub from: EdgeEnd, pub to: EdgeEnd,        // { node, member?, role?, multiplicity?, navigable }
    pub label: Option<Label>,                  // { event?, guard?, effect?, text? }
    pub stereotypes: Vec<Stereotype>, pub order: Option<u32>,
    pub source: Option<SourceRef>, pub hash: Hash,
}
pub struct Multiplicity { pub lower: u32, pub upper: Option<u32> }   // None = *
pub struct SourceRef { pub file: String, pub ir: IrId, pub element: ElementPath,
                       pub span: Span, pub name_span: Option<Span> }
```

`NodeKind`, `EdgeKind`, `CompartmentKind` and `Stereotype` are closed, `#[non_exhaustive]` enums. Labels are structured so a client can style and speak their parts.

### 7.4 Stable IDs and refresh

- `NodeId` = `<irId>#<elementPath>` for an IR element; `<diagramId>~<role>` for a synthetic node (initial, final, the person). `EdgeId` = the element's path when the edge is an element (a transition, a route, a wiring), else `<from>-><to>:<kind>:<cause>`. `MemberId` = node ID plus member path.
- IDs depend on IR IDs and paths only, never on position. Because IR files are engine-emitted canonically, spans are stable for unchanged data.
- A rename changes IDs; a rename is a flow whose preview lists old and new names, so a client can carry positions over.
- Refresh: `ir.diagrams` lists `{id, kind, title, subject, hash}`; `ir.diagram {diagram, known?}` answers `{unchanged: true}` when the hash is known. Per-node and per-edge hashes let a client redraw only what changed. The `workspace` and `flow` events say when to ask.

### 7.5 Methods and exports

| Method | Params | Result |
|---|---|---|
| `ir.diagrams` (read) | `id?` | the list above, and `problems` |
| `ir.diagram` (read) | `diagram`, `known?`, `version?` (a frozen version) | `Diagram` or `{unchanged, hash}` |
| `ir.diagramText` (read) | `diagram`, `format: plantuml \| mermaid` | `{text, lossy: [...]}` |
| `ir.outline` (read) | `id`, `version?` | the file's elements with kinds, titles and `SourceRef`s |

CLI: `sherpa ir diagrams [<IR>]`, `sherpa ir diagram <id> [--format json|plantuml|mermaid]`, `sherpa ir outline <IR>`. PlantUML covers every kind. Mermaid covers class, state, sequence and flowchart forms; the others fall back to a flowchart and `lossy` says what was flattened. All are pure reads over the snapshot.

Placement: the model and D1–D9 in M3; D10, D11 and the methods in M9; golden diagrams of Lend in M10.

### 7.6 The engine-side contract for the new IDE

**Shape**
- The IDE depends on `sherpa-protocol` for typed params, results and events. `rpc.describe` remains as a runtime check that both sides were built from the same table.
- One native binary, no runtime to install; `sherpa --version` and `engine.version` name the commit it was built from. The IDE bundles it.
- Reads never block and never write. Writes are queued. Every write method that depends on what the person saw takes `base` or a packet hash.

**Events** (with `seq`, replayable by `rpc.since`): `flow`, `stage`, `progress` (carrying the meter), `finding`, `approval`, `waiting`, `workspace` (including `generated/` and `native/`), `inbox`, `release`, `log`.

**Reads the IDE can rely on**

| Need | Method |
|---|---|
| Project state at open | `workspace.state` |
| A flow: phase, step, who must act, meter, topic map, cumulative cost | `flow.status`, `flow.show`, `flow.cost` |
| The exact text of any staged packet, by hash, after a restart | `flow.packetText` |
| The brief and its changes | `brief.read`, `flow.briefDiff` |
| Questions from every source, grouped by subject, with evidence and proposed answer | `inbox.list` |
| IR text, any frozen version, Markdown view | `ir.read {version?, view?}` |
| Structure, diagrams | `ir.outline`, `ir.diagrams`, `ir.diagram`, `ir.diagramText` |
| References and a rename preview | `ir.refs`, `flow.preview` |
| Vectors, view trees | `ir.vectors`, `ir.views` |
| Traceability | `trace.matrix` |
| Diagnostics per file | `ir.check {id?}` |
| What generation would write, with tests marked | `generate.plan` |
| A generated file's provenance and the engine's bytes of it | `file.provenance`, `file.engine` |
| Drift | `drift.check` |
| Hand code with caps and decisions | `hand.list` |
| Gate results with provenance (`deterministic`, `sampled`, `replayed`, `flaky`) and verdicts | `gate.results`, `verdict.read` |
| Settings by target, release state | `target.show`, `release.show` |
| What `gc` would remove | `gc.plan` |

**Acts** (each a person's click, never implied): `flow.start`, `flow.answer`, `flow.review`, `flow.ready`, `flow.propose`, `flow.accept`, `flow.amend`, `flow.greenLight`, `flow.decide`, `flow.resume`, `flow.rebase`, `finding.decide`, `hand.*`, `release.cut`. Machine steps: `flow.next`, cancellable.

**Requirements on the IDE for diagrams** (for its own plan, not code): typed diagrams only, no client-side derivation from YAML or text; layout computed by the IDE (layered for state, activity, navigation, package and trace; depth-layered for class and component; lifeline order for sequence), with positions keyed by `NodeId`; click selects, "reveal" goes to `name_span` when the buffer's hash equals `Diagram.source`, and the caret's element highlights its node; read-only, with "Propose change…" and "Rename…" starting spec flows; a draft beside its last frozen version using `version?`; every node and edge in the accessibility tree with a spoken name built from the structured label, full keyboard traversal, a list view of the same diagram one keystroke away, kinds shown by glyph and text and never by colour alone, text not below 12 px, reduced motion honoured; export through `ir.diagramText`.

**New screens the workflow needs:** the two-phase interview with stepper, meter, topic map and proposal banner; the brief review with diff and Amend; the proposals view with high-risk items ticked one by one; clarify and harmonise questions in the inbox, labelled by who asks; the green-light drawer listing clarifications and accepted proposals with provenance.

---

## 8. Risks

| # | Risk | L / I | Mitigation |
|---|---|---|---|
| G-1 | The specification misses behaviour the old engine had and nobody wrote down | H / H | The S0–S2 reports and `docs/sherpa.md` Appendix A list known gaps; observed-behaviour notes from reading TypeScript; four owner reviews; "Deliberate differences" lists; the e2e scenarios cover every flow decision of decision 6 |
| G-2 | Spec writing and review become the bottleneck | M / H | Four packages, not seventeen reviews; summaries of differences; an unanswered question blocks only its rules |
| G-3 | The CEL library iterates maps in hash order, or lacks something the profile needs | M / H | M0 spike; the checker's map rule; canonical ordering at boundaries; fall back to the alternative library or a small evaluator of our own for the profile |
| G-4 | Authored model answers are unrealistic, so tests pass on fiction | H / M | The scripted developer and labels are real; shadow runs prove the code compiles; the one real run replaces the recording; roles blocked until G0 accepts |
| G-5 | Rewriting both packs is larger than estimated (about 50 templates, recipes for 12 scripts) | M / M | Old templates as input text; shadow run 1 early in M4; recipes specified in SP-B before any is written |
| G-6 | Recipes cannot express a step (the library build was 140 lines) | M / M | A pack-local POSIX script is allowed as a program; spec lists each old script's steps first |
| G-7 | Effort overrun on a from-scratch engine | M / H | Re-plan trigger after M4; M6–M8 are the least certain and are specified last, when the base is known |
| G-8 | CR-1 is built without the measurements it was to follow (S5-07 cost baseline, S6-06 tokens per turn) | M / M | The meter records both from the first run; the long-interview G0 case measures tokens per turn; compaction stays a follow-up |
| G-9 | No oracle means a wrong rule is implemented faithfully | M / H | Property tests state invariants independent of the rules; cel-spec and RFC vectors are external oracles; real tools at two shadow runs; the independent review of M10R (§5.1) |
| G-10 | The external suite and all past measurements are void | H / M | Stated in §6.2; the policy stays in shadow and the green light conservative until E9 on the new suite |
| G-11 | JCS forbids integers past 2⁵³ in hashed data | L / M | Refused at validation with a clear rule; such values are written as strings |
| G-12 | RE2-only `matches` refuses a pattern a model writes | M / L | The checker says so at G2; the prompt names the syntax; a G0 case covers it |
| G-13 | The owner's Mac is needed twice for shadow runs and once for the real run | M / M | Scheduled at M4, M10, M11; the session prepares everything and asks |
| G-14 | Scope creep from "designed in" items | M / M | §6.2 is the closed list; anything else is a later item |

---

## 9. Decisions for the owner

| # | Question | Recommendation |
|---|---|---|
| Q1 | Cut `sherpa/rewrite` from `sherpa/rust` @ `961c40f`, tag it `legacy-final`, and make the reset of §1.2 the first commit? | **Yes.** It is the only commit with all the documents. |
| Q2 | IR format: redefine it as 1.0 from Rust types (schemas generated), keeping today's concepts as input? | **Yes.** The concepts are functionality; the format is free. The "Deliberate differences" of `02-ir.md` will list every change for your review. |
| Q3 | One real-model run at the end (G0 acceptance and one recorded cold creation of Lend), on the subscription, after your go-ahead? | **Yes, once.** It is CR-1's OQ-5 run, widened to record the reference app. |
| Q4 | The reference app: "Lend" as described in §4.4, or another app you prefer? | **Lend**, or any app that keeps the table's eight needs. |
| Q5 | Packs without scripts: declarative recipes with generic extractors and CEL, superseding OD-22's `pack-tool`? | **Yes.** It keeps platform knowledge out of the engine. |
| Q6 | CEL by the specification, with the consequences of §3.7 (code-point strings, RE2 patterns, no list-producing comprehension over a map)? | **Yes**, library confirmed at M0. |
| Q7 | Human-edited config is never rewritten; engine-set values go to `.sherpa/settings.yaml`; IR files carry no comments? | **Yes.** It removes YAML editing entirely. |
| Q8 | Use-case diagrams from features, the person and port owners only; or add actors to the brief? | **The first.** Actors in the brief can be a later interview topic. |
| Q9 | After the rewrite: IDE first, then measure (OD-33's order), or measure first, or interleaved? | **IDE first**, unless you want E9's result before investing in the IDE's green-light screen. |
| Q10 | Which S3–S6 items are designed in (§6.2): accept the list, including the two new judges (S4-01, S4-02) and leaving S4-04 and `flow.plan` for later? | **Accept.** |
| Q11 | Spec language: English, like the rest of the repository, with `docs/sherpa.md` rewritten in Italian at M11? | **Yes.** |
| Q12 | Worktree flows: keep "a second server per worktree", or let one server serve a flow in a worktree through a `change` parameter (IDE follow-up F-06)? | **Decided in SP-C (owner, 2026-12-17):** one server serves a flow in a worktree, routing by the flow's stub (spec 08 Q-FLOW-7, FS-FLOW-62). |
| Q13 | Storyboard and diagram positions a person moves: a project file the engine writes through an act (`.sherpa/views/layout.yaml`), or the IDE's own data folder (F-24)? | **Project file through an act**, so a team shares them and the IDE still writes no project file. |
| Q14 | Nine stops (M0, four spec reviews, shadow runs at M4 and M10, M8, M11). Enough, too many? | **Keep.** The spec reviews are where the absence of an oracle is paid for. |

---

## 10. What I verified and what I did not

- **Verified by reading:** the repository layout and branch heads; that CR-1's commits and OD-32/OD-33 are on `sherpa/rust` only; the 12 pack scripts and their sizes; the CR-1 text including §11.1 and §12.1; the S3–S6 items; the IDE's use of Mermaid parsing and YAML parsing; the absence of a 0205 file.
- **Not verified:** the current capabilities of any third-party crate (parser spans, the CEL crate's map type and checker, `jsonschema`'s error detail, an SSH verification crate). M0's spikes settle each before any code depends on it.
- **An assumption to confirm in SP-A:** that no functional rule depends on comments inside IR files or on preserving a person's YAML layout. Everything I read says the engine alone writes the IR, but the specification must state it.