# Prompt files

Every instruction text the engine sends to a model lives here, one file per instruction, built into the
binary (FS-MODEL-16). A file's version is the value hash of its bytes (`prompt-file/1`). Each role
lists the files it uses in `src/prompts.rs`; every file belongs to at least one role. Milestones M6–M8
add the roles' files. A role that makes several kinds of check lists every file its checks use, and each
call names the file of its check.

| File | Role | Calls |
|---|---|---|
| `g1-contradictions.md` | `verifier` | `g1.contradictions:<brief>:<hash8>#s<k>` (07 FS-GATE-24) |
| `g1-trace.md` | `verifier` | `g1.trace:<brief>:<entry>:<hash8>` (07 FS-GATE-24) |
| `g1-harmonise.md` | `harmoniseJudge` | `g1.harmonise:<brief>:<hash8>#s<k>` (07 FS-GATE-27) |
| `interviewer-functional.md` | `interviewer` | `interview.turn:<link>:<n>` in a functional link (05 FS-BRIEF-11, 18) |
| `interviewer-architecture.md` | `interviewer` | `interview.turn:<link>:<n>` in an architecture link (05 FS-BRIEF-11, 18) |
| `read-back.md` | `interviewer` | `interview.readback:<link>:<n>:<attempt>` (05 FS-BRIEF-16) |
| `brief-writer.md` | `interviewer` | `brief.write:<link>:<n>:<attempt>` (05 FS-BRIEF-23) |
| `brief-delta-writer.md` | `interviewer` | `brief.merge:<link>:<n>:<attempt>` (05 FS-BRIEF-28) |
| `architect.md` | `architect` | `architecture.propose:<brief>:<hash8>` (05 FS-BRIEF-32) |
| `ir-semantics.md` | `irWriter`, `irReviser`, `scenarioWriter` | sent with each of their calls (06 FS-WRITE-02) |
| `ir-writer-clarify.md` | `irWriter` | `ir.write.clarify:<brief>:<hash8>[:<attempt>]` (06 FS-WRITE-03) |
| `ir-writer.md` | `irWriter` | `ir.write:<brief>:<hash8>:<kind>:<attempt>` (06 FS-WRITE-12) |
| `ir-writer-repair.md` | `irWriter` | `ir.write.repair:<ir>:<hash8>:<attempt>` (06 FS-WRITE-16) |
| `ir-reviser.md` | `irReviser` | `ir.revise:<ir>:<hash8>:<round>` (06 FS-WRITE-23) |
| `scenario-writer.md` | `scenarioWriter` | `scenario.write:<ir>:<hash8>:<attempt>` (06 FS-WRITE-28) |
