# 0059 What E0 changed in the engine

2026-12-12 · M7, E0 · `docs/m7/report-m7.md`. Each change below came from a real call that went wrong, and has a test.

**Context.** E0 ran the spec side of the notes sample with real models on a copy, from the approved brief. The stand-in of the tests answers as the sample's files are, so it never wrote what a model writes: an ID by a wrong rule, a description with `: ` in plain YAML, a question that only the files that use a domain can answer. E0 stopped on the domain (see the report); on the way it changed the engine in these ways.

**Decision.**

1. **IDs.** The writer's prompt stated "the file is named `<id>.<kind>.yaml`", which the sample does not follow; the writer named the domain and the feature both `notes`. The prompt now gives the sample's convention (`notes.domain`, `notes.feature`, `notes.note-store`, `notes.app`; the file `<part>.<kind>.yaml`). Two files with one ID (`ids/file`) or a cycle of requirements go back to the writer, not to the reviser: they are not a repair of one file. (08473f9)
2. **The reviser never writes a file that does not load.** Its operations are applied in memory and checked against the schema; when they add a schema error they are refused, all of them, and nothing is written. Its prompt says to quote texts that hold `: ` and gives the schema's lengths. Operations a program refuses go back to it once, in the same round, with the reasons (`ir.revise:<ir>:2`). (caaf172, a404e42)
3. **The errors of G2's first layer are repaired.** They are not findings, so the reviser never saw them, and a draft with one had no way forward. `ir revise` now gives them to the reviser as findings to patch (`ir.revise.repair:<ir>:<n>`), except what the draft cannot fix itself: a provider still a draft, an edit outside the engine, a locked scenario. (caaf172)
4. **The probe's Markdown view** escapes `|` in table cells as `\|`; the probe asked whether `\|\|` was the operator. Its prompt says how to read it. (d0fb3b7)
5. **The semantics page** now says where invariants are checked (a use-case `check` with value and type, nowhere else), what `apply` changes (the state field only; no transition, its `else`), what `==` compares (field by field) and that editability in a state is said by the use case that edits. The probe asked it of the domain every round; the interpreter already did exactly this. (00450ea)
6. **A person's decision on a finding** held while the whole file did not change: a reviser's patch elsewhere brought the same finding back to the owner. It now holds while the element the finding is about is unchanged (`elementHash`: every object of the file with that ID). (87d4c9a)
7. **The probe on a required file** (a domain, a port), read alone because it freezes first, does not ask what the files that use it decide: who builds a value, who gives an ID, when an event is sent, where an invariant is checked, where a value may be edited. (f0f6fe5)

**Limits.** Each fix was made on the evidence of one run, by the same agent that built the judges: a check of each on the next real runs belongs to E0's resumption and to M9. Fixes 4, 5 and 7 change prompts, which changes G0's fingerprint: the baseline accepted on E0's copy before them no longer covers them, and P7 says so.
