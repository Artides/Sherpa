# 0050 Random walks are stored oracles beside the vectors, and both are checked against the engine at G3 and G4

2026-12-12 · M6b · "Random walk" in the bilateral brief (`docs/review/6-spec-brief.md`, Definitions) and the revised plan, section 3; `docs/m6/study-m6b.md` §1.1

**Context.** The scenarios a model writes cover the cases someone thought of. D2 asks that every accepted regeneration give the same observations on the scenario vectors and on seeded random walks. And `vectors.json` was already a stored oracle that nothing computed again: a hand edit of an expected record would change what the tests check without touching the IR, its provenance or G2.

**Decision.**

- **A walk** is a synthetic scenario (`src/core/interpreter/walks.ts`): a start (an entry, or a screen with parameters drawn from the plain values of their types), up to 12 events a person can send (the events no effect or route sends on its own; mostly ones the state handles, sometimes ones it ignores), with arguments drawn from the values on the screen and the plain values of their types. Port calls are answered from the contract: a declared error one time in four, otherwise a value of the output type that the postconditions accept (lists are built from items a one-item answer may hold). The interpreter draws only through a hook the walks pass; a written scenario never has one. A walk the interpreter refuses at its start is dropped; an event it refuses is replaced by another, up to six tries a step.
- **Thirty walks a feature**, `walk01`…`walk30`, distinct by their records, each stored as an ordinary scenario (`start`, `steps`, `ports`) with its records, so it runs again exactly. A written scenario named `walk<digits>` fails G2 layer 1 with `walks/reserved`.
- **The seed** of walk *i* is derived from the hash of the IR's content without its version and its freeze record (`walkSeed`). The brief says "from the IR hash"; the IR hash includes the version, and a seed that moved with it would give other walks, other tests and another code hash on a version bump that changes no element, against D3. Any change to an element gives other walks.
- **`walks.json`** beside `vectors.json` in `.sherpa/tests/<ir>/<version>/`, written at freeze for a feature. Both files carry `oracle`, the oracle version (`ORACLE_VERSION`, 1.0.0): the semantic version of the interpreter's records, which for the walks covers the generator and its seed. It changes only when a computation gives another result.
- **Stored, then only read.** `generate` reads the stored files; it never computes them. The walks reach the code through the engine, not the packs: their IDs and titles join the `scenarios` the `scenarioTests` unit's template iterates, and their records join the `scenarios` array of the feature's vectors unit. The template text, the pack version and every model unit's key stay as they were (model units never see scenarios). The composition's end-to-end tests keep the written scenarios; their copy of the vectors also carries the walks' records, unread.
- **The check at the entry of G3 and G4** (`oracle.ts`). Same oracle version as the engine: compute the files again from the frozen IR and compare bytes; a difference is `oracle/edited`. Another version, or no file: compute nothing, change nothing, fail with `oracle/version` and name the rewrite command. G4 checks the app and every IR below it.
- **`sherpa vectors write <ir>` and `sherpa walks write <ir>`** rewrite a frozen IR's stored oracle with the engine's version and list the records that change. They are the declared event the brief asks for: the tests change at the next `generate`, the code hash with them, and G3 opens again.
- **`trace/walk`** in G3 layer 1, as `trace/scenario`: each walk has a `test_<id>` and the test ran. The traceability report and the packet show the walks as one line (count, seed, passed); the walks' test names are left out of the report's list of tests.
- **The self-test** (`walkSelfTest`) runs the walks on every mutant of the feature (0026) and counts the mutants they notice. The owner set the threshold at 80% of the mutants that are not invalid (2026-12-12). A test holds it on the sample's feature; it is not a gate.
- **The golden test** is a test of the suite (so CI runs it): the sample's stored oracles must be what the engine computes. A change of the outputs without a new oracle version fails it.

**What was measured** (2026-12-12, this machine, in a copy of the sample with "iPhone 18 Pro" and Gradle 8.14.5):

| | Before | With the walks |
|---|---|---|
| Scenario tests of `notes.feature` | 12 | 42 |
| Android, `testDebugUnitTest --rerun`, median of 3 | 1.42 s (tests 0.11 s) | 1.41 s (tests 0.19 s) |
| iOS, `test-without-building` of `NotesFeatureTests`, warm, median of 3 | 2.60 s (tests 0.05 s) | 2.78 s (tests 0.15 s) |

The tests run on both targets with no change to a template, a pack version or a model unit's key (the ten model units of each lock are unchanged), and the whole test command takes at most 1.07 times as long. The execution of the tests alone takes up to three times as long on iOS, on fractions of a second.

Self-test on the sample's feature: 59 mutants counted; the walks notice 53 (89.8%), the written scenarios 53; one mutant only the scenarios notice (the use case `editNote` no longer makes the check `validateChanged`: no walk sends an edit the check refuses).

**What the walks do not prove.** They see what the IR defines as an observation (screen, state, view state, visible nodes, port calls); layout and timing are not observed, as D2 says. They are drawn from plain values, not from a model of real use: a behavior reached only through a long or specific sequence may be missed, and 30 walks of at most 12 events are a sample. A mutant they do not notice is reported, not hunted.

**Found on the way.** The vectors the sample's domain and port were frozen with were no longer what the engine computes: the values tried for invariants and contracts changed in the closing pass (ac3faae), and the stored files were never computed again. `vectors write` showed it (`changed: invariants`, `changed: cases`) and rewrote them; the domain's tests and the port's contract cases change with them. This is the case the oracle check exists for.

**Consequences.** The sample's four vectors files carry the oracle version, its feature has `walks.json`, and its generated trees were regenerated by program (template and data units only; no model was called for it). The code hashes of the sample's G3 change, as planned: the approvals are given again once at the end of M6b. A template unit whose scope holds another IR's vectors (the composition root, the port's interface) changes its header line, not its body.

**Rejected.** Recomputing the walks at every generation: a change of the interpreter or the generator would change approved test files on its own. Walk IDs from the seed: unreadable in a test list, and the order already makes them stable. A pack change to iterate over the vectors: the brief keeps the packs unchanged before M14, and the scope was enough.
