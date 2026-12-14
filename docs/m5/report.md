# Closing pass: stop report

2026-12-11 · after M4, on the request to close everything that remained. Waiting for review.

**State in one line:** the two acceptance criteria that did not hold after M4 now hold (one command takes the sample from the recorded interview to G4 on both targets; G0 passes with real models), the stubs are built, and the real run of the spec side reaches four valid IR files but no frozen one.

## What exists

- **Verifier that finds the seeded defect.** The rule check lists every element a rule is about before it judges, and the golden case seeds a defect that is one by the words of the rule. Decision 0037.
- **Risk-based review** at G2 layer 4 and G3 layer 3: one fresh reading by the high-risk reviewer, which blocks only with words a program finds. Decision 0038.
- **`scripts/demo.sh --by <name>`**: the sample from the recorded interview to G4 complete on both targets, on a copy, with no model call and the real Xcode and Gradle; `sherpa generate --reuse <tree>`. Decision 0039.
- **`openai-compatible` provider** for local and other models, and `providers.<name>.adapter`. Decision 0040.
- **Host apps of the sample**, written by hand as an app's owners would: `examples/notes/app/ios` (Xcode project) and `examples/notes/app/android` (Gradle application). Decision 0041.
- **`timestamp`, `duration`, `bytes`**: one wire form, the interpreter computes on them, both packs bring a runtime only where an IR uses them. Decision 0042.
- **CI** workflow and `.nvmrc` (Node.js 24); `engines` asks for 22 or later. Decision 0043.
- **Spec side met real models**: `sherpa interview --answer`, the writer writes the catalog of texts, the engine fills a missing asset hash. Decision 0044.
- **The sample**: eight G3 approvals and the G0 baseline recorded as Claudio Pisanu, as he chose; one finding dismissed in his name, on his answer. The Android store flushes before it replaces its file. The Android views scroll.

## How it was verified

On this machine (Xcode 27.1, JDK 21, Android SDK, Gradle 8.11.1, Node.js 25.9), 2026-12-11. Models through the Claude Code subscription.

| Check | Result |
| --- | --- |
| `npm run typecheck` | exit 0 |
| `npm test` | 19 files, 271 tests pass (259 at M4) |
| `scripts/demo.sh --by "Demo Person"`, real tools, after the last change | exit 0; G4 pass, 26 and 27 tests, 112 observations per target |
| `sherpa gate run G3`, real, 4 IR files × 2 targets, in place | every pair passes layers 1 to 3 after the three findings below were answered |
| `sherpa gate run G4 notes.app`, in place | pass: drift 0, integrated build, parity, eight G3 approvals, none open |
| `sherpa eval`, real, in place | G0 pass: both targets generated at the first check with 53 of 53 tests, probe recall 1, verifier agreement 1 with no false alarm, $0.51. Run again by `--accept`: pass, and the baseline is recorded |
| Verifier on the seeded file, 5 real readings | 5 of 5 find the defect, nothing else raised |
| Wire types: a type with all three, real Haiku, Xcode and Gradle | both targets written at the first attempt, tests pass on its 19 vectors |
| Android host on an emulator | a note created and listed through the real store; with the keyboard open the editor scrolls and Save is reached; saving an empty title shows the notice |
| iOS host | builds; launched on a simulator and the first screen seen. No flow driven |
| Interviewer, G1, IR writer, real, on an empty copy | brief after 7 questions; G1 pass after one fix; four valid IR files at the second attempt of the writer |
| Real G2 of the files the writer wrote | the domain stops at the probe with five blocking questions; the other three wait for it |

### What the real G3 found

- **A real defect in the Android store** (high-risk review, Fable 5.2): the new file was moved over the old one without being flushed, so a power loss could empty it. Accepted and fixed; the review passed on the new code.
- **`NoteListScreen` and the checklist statement on scrolling**: the statement was loose and the finding wrong by the code (the rows are a lazy list with a weight). I rejected it with the line and sharpened the statement.
- **`NoteLifecycle.Event` and the team rule TR-3**: rejected twice by me as author, raised again, escalated, dismissed by Claudio Pisanu's answer to my question.
- On iOS the same review gave four advisory findings on the store (no timeout, causes discarded, an existence check that can lose the store, no data protection class). They are in the findings file for whoever owns that module. I did not fix them.

### Defects of the engine found in this pass and fixed

- Layer 2 of G3 counted findings of other layers, so an accepted finding of the review could never be reviewed again.
- A person's decision on a finding of G3 found no decision log.
- A draft that binds an asset without a hash was invisible to the pass that fills hashes.
- The IR writer could not write the catalog its own keys need.
- A Swift package with one library has no `-Package` scheme: the build of a one-module project failed for a reason no model could repair, and cost five attempts across two models before I saw it.
- G2 counted, for a composition, units of the pack that do not exist for that file.

## Deviations

- **The sample is still the stand-in's on the spec side.** I had said it would be replaced if the real run reached four frozen IR files. It reached four valid drafts. Reason and detail in 0044.
- **The G1 and G2 approvals of the sample are still by "sample developer"**, the fictional person of the sample. Only the G3 approvals, the baseline and one dismissal are in a real person's name.
- **`ir-semantics.md` was changed and changed back** within this pass; it ends as it was at M4.
- **Run logs are now ignored by git** (`**/.sherpa/runs/`). The comment in `.gitignore` used to say they were kept; earlier milestones removed them by hand before each commit.
- **Not on Node.js 24.** The command that would have fetched it was refused by the permission classifier of this session, and I did not retry it. The suite ran on 25.9.
- **The interview needed `--answer`**, which did not exist: without a terminal there was no way to answer the interviewer.

## Not verified

- No role has run on a local model: Ollama here has none installed. The adapter met a fake server in tests and the real endpoint only as far as its 404.
- The CI workflow has never run.
- The escalation to Sonnet has still never repaired anything for real. Its one real run in this pass was on the build that could not be repaired.
- No real model has gone through the rounds of G2 to a frozen IR.
- No flow was driven in the iOS app.

## Open questions

1. The five probe questions on the domain IR the real writer wrote: should the writer be given the sample's conventions (who sets an ID, when invariants are enforced) in its prompt, or is that the author's work at G2 every time?
2. A decision on a G3 finding goes into the decision log the IR writer reads. Should the writer see only decisions of the spec side?
3. The four advisory findings on the iOS store: fix them in the sample, or leave them as an example of advice?
4. Still open from before: equivalent mutants in the mutation score; Gradle named or downloaded; the pilot app; the package name stays a private placeholder.

## Cost

Engine API cost: $0. Everything went through the subscription. At API prices, from the run logs: the real spec side $5.59 (the IR writer's five calls are $5.36); the runs in place on the sample $1.13 (69 calls: the generation of the Android views and the G3 runs with the review by Fable); the two full evals $0.51 and $0.14; earlier experiments of this pass, in scratch copies whose logs I did not total, roughly $1 more.

## Reproduce

```sh
npm install && npm run typecheck && npm test
./scripts/demo.sh --by "<your name>"                         # needs Xcode with a simulator, a JDK, Gradle
npm run sherpa -- gate run G4 notes.app --root examples/notes
npm run sherpa -- eval --check --root examples/notes         # nothing G0 watches changed since the baseline
npm run sherpa -- eval --root examples/notes                 # calls models: about $0.50 at API prices
```
