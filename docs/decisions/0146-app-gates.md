# 0146 The app at G3 and G4: what code people own asks for, the app's debug build, the product's declarations

2026-12-13 · M16 · study §3.5; owner's answer 0140 (q4). Amends 0029 (G4 gains a layer; G5 follows for distribution).

**Decision.**

- **G3 of a port, per target, before any tool runs** (`deliveryProblems`): `capability/undeclared` when the module's sources match a capability's `apis` the port does not declare, or a hook body matches any (a hook refines a view and asks for nothing); `privacy/reason` when a required-reason API is used and no mark of the port gives a reason; `port/provider` (0144).
- **G3 of a composition** a target delivers as an app: `buildApp`, a debug build needing no device and no signing, after the integrated build; recorded as `app.build` in the report.
- **G4 layer 5**, named by the form's `check` (`project`), after `pipeline` and only when the pipeline is complete: per delivering target, the unsigned `release` build, then `declared`, whose `SHERPA-DECLARED {"kind","value"}` lines the engine compares with `appFacts`: a derived value the product lacks is `project/undeclared`; a value of a compared kind nobody explains, and the pack does not list as `implicit` (`*` matches), is `project/extra`; a privacy category the data uses derive and the manifest lacks is `project/undeclared`; another display name is `project/name`; a placeholder icon is a `project/icon` warning. No record, secret or date is read, so G4 stays reproducible on any Mac.

**What was checked.** The sample's G3 and G4 tests pass with the fake app build and `declared` built from `appFacts`; `test/project.test.ts` seeds each rule.
