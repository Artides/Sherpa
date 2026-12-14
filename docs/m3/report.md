# M3 stop report

2026-12-11 · the Android slice. Waiting for approval before M4.

**State in one line:** the notes sample is generated for Android by Haiku 5.5 from the same frozen feature, domain and port IR files as the iOS code, and passes G3 layers 1 and 2 on both targets with real builds, tests, native modules and verifier. Layer 3 is a stub. Layer 4 is a person's approval, and none is recorded: that is yours to give.

## What exists

- **A core without a target language.** A pack now says how its code and its tools are read (`read` in `pack.yaml`): source files, problem lines, test lines, public declarations, imports, dependencies. The Swift patterns moved from the engine into `packs/ios`. Templates and paths get the names of an IR in the spellings a target needs (`NotesNoteStore`, `notes-note-store`, `notes.notestore`). Decision 0024.
- **The Jetpack Compose pack** (`packs/android`, `sherpa pack install android`): manifest, 17 templates, 5 stubs, architecture rules, 7 code rules checked by a program, the implementer's guide, a 7-item checklist for the verifier, and adapter commands for format, lint, build, test and port contract. Decision 0025.
  - **Project.** One Gradle build under `generated/android`, a module per IR: domain and port are Kotlin/JVM libraries, the feature is an Android library with Compose. Kotlin 2.0.21, AGP 8.9.1, minSdk 26.
  - **State holder.** `ViewModel` with one `StateFlow` of a state data class (phase, fields, derived values, visible and enabled nodes), as you chose.
  - **Errors.** Result types instead of exceptions: Kotlin has no typed throws, so nothing throws and the compiler makes every caller handle both cases.
  - **Tests.** JUnit on the JVM, run by Gradle, no emulator, as you chose. They replay the frozen vectors step by step.
  - **Navigation.** Navigation Compose shows the flow's stack; the stack stays the one source of truth.
- **The Android store people own** (`examples/notes/native/android/notestore`): a JSON-file store in Kotlin, written by me as the owning team would, with a contract test that prints the observations the engine checks.
- **Mutation testing of scenarios in G2 layer 1**, as you asked. The engine changes a feature IR one small step at a time and runs the scenarios on each copy with the reference interpreter; no model is called. Changes nobody notices are warnings and go into the approval packet; below `limits.mutationScore` (default 0.8) the layer fails. Decision 0026.
- **The sample on two targets.** `targets: [ios, android]`, both packs, both `generated/` trees and both native modules are committed.

## How it was verified

Commands run on 2026-12-11, on this machine (Xcode 27.1, JDK 21, Android SDK, Gradle 8.11.1 from `~/.gradle`).

| Check | Result |
| --- | --- |
| `npm run typecheck` | exit 0 |
| `npm test` | 14 files, 215 tests pass (205 at M2) |
| `./scripts/demo-m1.sh` | exit 0 |
| `sherpa ir check --root examples/notes` | 4 files, 0 findings |
| `sherpa generate --target android --root examples/notes` | 34 units current, 0 model calls; real ktlint, build and tests pass (2 domain tests, 11 scenario tests) |
| `sherpa gate run G3 <ir> --target android --root examples/notes`, three IRs | layers 1 and 2 pass, layer 3 stub, layer 4 needs a person, for each |
| `sherpa generate --target ios --root examples/notes` | 16 template files got a new header stamp (their inputs gained fields for Android), nothing else changed; 10 model units current, 0 model calls; real build and tests on the simulator pass |
| `sherpa gate run G3 <ir> --target ios --root examples/notes`, three IRs | layers 1 and 2 pass, layer 3 stub, layer 4 needs a person, for each |

**The real Android runs**, through the Claude subscription, on a copy of the sample outside the repository:

- **Generation, first run.** Haiku 5.5 wrote the 10 model units in 10 calls. Formatter, static rules, ktlint, build and tests passed at the first check: 2 domain tests and 11 scenario tests. No repair turn.
- **G3, first run.** Domain and port passed layers 1 and 2. The feature failed layer 2: the verifier found, with a quote that a program confirmed, a private helper enum in a view, against the team rule TR-3 (a generated type is named after its IR element). I changed the pack, not the finding: a code rule now forbids a unit to declare a type of its own, and the guide says so.
- **Generation, second run**, with the changed pack: again 10 calls, no repair.
- **G3, second run.** All three IRs pass layers 1 and 2. The port's 17 contract calls ran against the Kotlin store.
- **The feature IR.** `git diff` shows no change to the domain, port and feature IR files or their frozen copies.

**What the in-place run found.** G3 on the port failed in the repository and passed on the copy: the engine gave the module's folder as a path relative to where it was started, and the command runs inside that folder. Fixed, with a test; the same defect was in M2 for iOS and had not shown because I had run G3 on copies with absolute paths.

**Mutation testing on the sample.** 59 changes, 52 caught, 88%. The 7 nobody notices: four assignments that clear `failure`, two transitions that close the editor (equivalent: the screen is gone either way), and the validation of an edited note. The last is a real hole in the scenarios: no scenario edits a note into an invalid one.

**Tests added (10, none calls a model or Gradle):**

- **Readers.** Kotlin compiler errors, ktlint findings, JUnit lines and failed tasks from Gradle output; public declarations and imports of a Kotlin file.
- **Android generation.** The Gradle project from the IR files that gave the Swift package, with the frozen files compared before and after; both locks current side by side.
- **G3 on Android.** Layer 1 for the three IRs with stand-in tools; an approval on one target says nothing about the other.
- **Negative, Android.** A type of its own, an import outside the architecture, an import of a sibling of an allowed package, a throw, a missing public declaration; a failed build and a failed JUnit test.
- **Negative, contract.** A module whose contract test does not start gives one finding with the tool's words.
- **Mutation.** The score and the unnoticed changes in the approval packet; layer 1 fails under `limits.mutationScore` before any model is called; fewer scenarios give a lower score; a file without scenarios is not measured.

**Not verified:**

- **Nothing ran on a device or emulator.** Composables, the Navigation Compose host, string resources and animations are compiled only.
- **Escalation and repair on Android.** No repair turn was needed, so the repair loop never ran against Gradle output with a real model. Its readers are covered by tests with stand-in output.
- **The spec side with real models.** Still frozen with stand-in answers. I ran the real G2 once on the composition: layers 1 and 2 passed, and the probe returned 20 blocking questions, most about the frozen IR files the composition requires (which transition wins when two match, what counts as a character, what happens on a timeout). See open question 1.
- **Other machines.** The sample's configuration names a Gradle under `~/.gradle/wrapper/dists` with a folder name that depends on the wrapper that downloaded it.

## Deviations from the brief and from your answers

- **Navigation Compose follows the flow.** The flow's stack is what the tests drive; the navigation host is moved to match it. The system's back gesture does nothing, because it is not a route of the IR.
- **Result types on Android, typed throws on iOS.** The two targets differ in how a failure travels; the vectors they pass are the same.
- **No Gradle wrapper** in the generated project: a wrapper needs a binary file.
- **The sample's composition was frozen again**, at 0.1.0, with both targets and the recorded stand-in answers. Its earlier frozen copy and approval were replaced.
- **Mutation "caught" is wider than "a scenario fails".** It also counts a scenario that records something else, because the generated tests compare every record.
- **`contract/tests` replaces a list of `contract/broken`** when the module's test does not start at all.

## Cost

Engine API cost: $0. Everything ran through the subscription. In API-equivalent dollars, from the run logs:

| Run | Calls | Cost |
| --- | --- | --- |
| Android generation, first | 10 | $0.047 |
| Android G3, first, three IRs | 26 | $0.015 |
| Android generation, second | 10 | $0.034 |
| Android G3, second, three IRs | 26 | $0.015 |
| In-place runs in the sample: verifier of G3 on both targets | 78 | $0.024 |
| The real G2 on the composition | about 14 | about $0.02, estimated |

M3 in total: about $0.15. The log of the real G2 on the composition was lost with its scratch copy, so its row is my estimate. The run logs of the in-place runs are not committed (`.sherpa/runs` is still an open question).

## Open questions

1. **The probe on real models.** One real G2 gave 20 blocking questions on an IR the stand-in passes. Some are real gaps in the IR semantics that the engine documents nowhere the probe can read (transition order, string length unit). Should M4 start with a real spec-side run and a page of IR semantics given to the probe and the implementer, before G4?
2. **G3 approvals.** Six are open, three IRs on two targets. Commands: `npm run sherpa -- approve G3 <ir> --target <ios|android> --by <name> --root examples/notes`.
3. **The scenario hole.** Should I add the scenario "an edit that makes the note invalid is rejected" to the sample? It changes the feature IR, so both targets are generated again.
4. **Equivalent mutants.** Keep them in the score, or let an IR mark a change as equivalent with a reason?
5. **Gradle.** Is naming the program in the configuration acceptable, or should the engine download a pinned Gradle itself?
6. **Still open from earlier:** package name, copyright holder, CI, Node 25.9 is not an LTS, `.sherpa/runs` in git, the first adapter for local models.
