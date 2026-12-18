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
| `g2-fact.md` | `verifier` | `g2.fact:<ir>:<element>:<slice8>` (07 FS-GATE-31) |
| `g2-rule.md` | `verifier` | `g2.rule:<ir>:<rule>:<slice8>` (07 FS-GATE-31) |
| `g2-coverage.md` | `verifier` | `g2.coverage:<ir>:<entry>:<slice8>` (07 FS-GATE-31) |
| `g2-trace.md` | `verifier` | `g2.trace:<ir>:<element>:<slice8>` (07 FS-GATE-31) |
| `g2-probe.md` | `probe` | `g2.probe:<ir>:<target>:yaml` and `…:markdown` (07 FS-GATE-32) |
| `g2-blind.md` | `blindScenarioJudge` | `g2.blind:<ir>:<hash8>#s<k>` (07 FS-GATE-33) |
| `g2-intent.md` | `intentJudge` | `g2.intent:<ir>:<hash8>` (07 FS-GATE-34) |
| `g2-risk.md` | `highRiskReviewer` | `g2.risk:<ir>:<hash8>` (07 FS-GATE-35) |
| `g3-skill.md` | `verifier` | `g3.skill:<ir>:<target>:<item>:<path8>` (07 FS-GATE-42) |
| `g3-risk.md` | `highRiskReviewer` | `g3.risk:<ir>:<target>:<code8>` (07 FS-GATE-42) |
| `evaluator.md` | `evaluator` | `gate.evaluate:<flow>:<hash8>` (07 FS-GATE-37) |
| `diff-reader.md` | `diffReader` | `flow.read:<flow>:<n>` (08 FS-FLOW-42) |
| `cross-platform.md` | `diffReader` | `flow.crossPlatform:<flow>` (08 FS-FLOW-46) |
| `implementer.md` | `implementer`, `escalationImplementer` | `gen.write:<unit>:<hash8>` (09 FS-GEN-27) |
| `implementer-repair.md` | `implementer`, `escalationImplementer` | `gen.repair:<ir>:<hash8>:<attempt>` and its turns (09 FS-GEN-31) |
