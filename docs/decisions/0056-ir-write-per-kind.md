# 0056 The IR writer writes one kind of file at a time; from the second attempt the reviser repairs

2026-12-12 · M7 · `docs/m7/study-m7.md` §1.2. Amends 0013 (the IR written in one call, every file again on each attempt).

**Context.** One call returned every file of a brief, and each refused attempt rewrote all of them: an error in the domain cost a new feature, and a correct file could come back changed. The calls were also the largest of the flow (48k tokens of output for the sample).

**Decision.**

- **Per kind, in freeze order:** domain, port, feature, composition. Label `ir.write:<brief>:<kind>:<attempt>`. Each call carries the same sources as before plus the files written so far in the run, and is told to write only that kind; the catalog of texts goes with the feature. A file of another kind is refused (`writer/kind`), with the other refusals of the path allowlist. A kind the brief does not need may return nothing; a run that writes nothing fails with `writer/empty`.
- **Repair from the second attempt.** When the files of a kind exist and parse, and what is wrong comes from the deterministic checks, the file is not written again: `repairDraft` gives the reviser (role `irReviser`) the draft, the decisions its authors read and the diagnostics as findings to patch, label `ir.write.repair:<brief>:<ir>:<attempt>`. Its operations apply all or none and are recorded as the reviser's in the file's log, so the draft still replays. A refusal of the path allowlist, or a file that does not parse, goes back to the writer as before.
- **No scenarios from the writer** (0055): the feature is written with `scenarios: []`; `scenario/coverage` is not a reason to refuse an attempt.
- The sample's recording, the demos and the CLI test run `scenario propose notes.feature` after `ir write`.

**What was checked.** The calls come one per kind in order, and the feature's call sees the domain and the port and not the composition; a file of another kind is refused and asked again; a broken domain is repaired by one reviser call, with the log `irWriter, irReviser` and a replay that holds; when the repairs change nothing the run stops after the attempts the config allows; the flow from the interview fixture gives the sample's files, the feature's scenarios by `scenario propose`.

**Limits.** The writer of a later kind cannot change a file of an earlier one: a feature that needs a type the domain lacks fails its checks, and the run stops. That is what the attempts limit then reports; the domain is reopened through the reviser at G2.
