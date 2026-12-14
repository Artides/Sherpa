# 0047 Every IR draft is the end of a recorded chain of operations, replayed with no model

2026-12-12 · M6a · R2 of the bilateral brief (`docs/review/6-spec-brief.md`, "Provenance"); `docs/m6/study.md` §1.2

**Context.** Nothing told a draft the engine wrote from one edited by hand, and the findings of G2 were answered by editing the IR from outside the engine. The brief asks that only engine operations write the IR, and that a program can apply them again to get the same bytes.

**Decision.**

- **The operation log.** `.sherpa/ir/operations/<file>.jsonl` (`notes.domain.jsonl` for `.sherpa/ir/notes.domain.yaml`), one JSON line per operation: `from` and `to` (the sha256 of the file's bytes before and after, `null` when absent), the operation, the role, the run, when. "Provenance" stays the word in documents; in code it is the operation log, because `src/core/ir/provenance.ts` already means where an element comes from.
- **Three kinds of operation.** `write`: a whole file as a role returned it (the IR writer today, each attempt). `set`: what a program set and removed in the YAML, by name (`link`, `asset-hash`, `bump`, `freeze`) and arguments (the paths and the values). `remove`: a writer's earlier attempt taken away. Program operations are applied through the same function the replay uses, so the bytes the engine writes and the bytes the replay gives cannot differ.
- **The chain of a draft** is everything after the last `freeze`. It starts at nothing (a first write) or at the bytes of a frozen copy (after `bump`).
- **`ir/hand-edited`.** G2 layer 1 fails a draft whose bytes are not the `to` of the last line of its log, or that has no log. Frozen files are not checked: their bytes are in the frozen copy, which `freeze/tampered` already guards.
- **`sherpa ir replay [<ir>]`** applies the chain of every draft again from its start and compares the bytes at each step and at the end. It calls no model and writes nothing. CI runs it on the sample.
- **The reviser (M6a, next)** records its patches as operations of their own kind, addressed by element; the writer of M7, one file at a time, the same way.

**The limit, as the brief states it.** An agent with access to the disk can forge a coherent chain: a `write` of the edited bytes replays as well as a real one. The log makes every change reproducible and stops shortcuts; it is not a cryptographic proof of who wrote what. Who wrote what is said by the run log and, for people, by signatures (0046).

**Consequences.** The sample has no draft, so nothing migrates: its four files are frozen. The tests stand in for engine operations when they change a draft (`edit` records a `write` with the role `test`); `handEdit` changes it outside the engine, for the negative tests. A draft made before this change fails G2 until it is written again by the engine; there was none in the repository.

**Rejected.** A hash of the draft in the freeze record only: it would say a draft changed, not how, and could not be replayed. Logging a diff of text lines: a program operation is shorter and exact as the paths and values it set, and a model's output is kept as it came.
