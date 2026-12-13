# M8–M15 in parallel streams

Decided with the owner on 2026-12-12, after M7's E0. The plan of `docs/review/3-piano-rivisto.md` is kept whole; the work is split into streams that run at the same time, each in its own git worktree, and are merged one at a time.

## Streams

| Stream | Branch | Milestone part | Decisions |
|---|---|---|---|
| A | `s/m8-code` | M8: the diff reader and its isolated context, G0 case `notes-diff-questions`, the loop of 2.4 with divergences as questions, the three checks on the draft (4.3), `scripts/e1.sh` | 0060–0069 |
| B | `s/m9-eng` | M9: replay job for CI, D3 (effort, provider, promptHash in fingerprint and provenance), G0 by group, canary, the cold proof's harness, the policy's G3 verdict in shadow, extended mutants, new G0 cases | 0070–0079 |
| C | `s/m10-pilot` | M10: `examples/steps` (the `StepSensor` port, L4, high risk, `availableFrom`), host apps and permissions, interview with options and read-back (G0 case `notes-interview-vague`), the iOS store findings, Gradle pinned by the engine | 0080–0089 |
| D | `s/m12-hand` | M12: the ladder of 5.1 for code people write | 0090–0099 |
| E | `s/m14-views` | M14: view tests in the packs, optional ports, neutral hooks, `l0/platform-name` | 0100–0109 |
| F | data, blind | M9's suite of seeded IR defects (40, of which 15 held out) | — |
| G | data, blind | M8's 10 changes with expectations held aside | — |
| later | `s/m13-change` | M13, after D and A are merged | 0110–0119 |
| H | `s/m16-project` | M16, the MVP's app delivery: the native app project as the deliverable (app facts in the IR, pack `deliver.app` units, the end of the host apps of 0041), pack-declared settings with scopes in place of `adapters`, secrets by reference, one owner-signed release record per app, G4 layer `project`, G5, the `target`, `release` and `tools ensure` commands, and the open door to the library (study §3.9); study `docs/m16/study-m16.md`. After B, C, D and E are integrated; **before** the integrator's M10 real run and before M15. Its schema changes, the one pack bump to 0.3.0 and the writer's prompt land in one merge, so the sample is regenerated once and G0 re-accepted once, in the M10 run | 0140–0149 |
| later | `s/m15-server` | M15, after M13 and M16 | 0120–0129 |
| later | — | M11, after C and A, and go/no-go 1 | 0130–0139 |
| later | `s/m17-library` | M17: library delivery (the choice in the interview and the brief, the public surface, semver, registry forms, the consumer check, G5's library variant); study `docs/m17/study-m17.md`. After M16, and after M15 (it must not delay the MVP); it may run beside M11 and M13 | 0150–0159 |

M7's report and its decisions use 0059.

## Rules for every stream

- Work only in your worktree and branch; never push; commit with `git -c user.name=mobliam -c user.email=mikelewilliam92@gmail.com commit`, no attribution lines.
- **Shared files.** `src/core/api.ts`: add functions, do not reorder or rewrite others. `src/cli/main.ts`, `src/server/rpc.ts` and `README.md`: do **not** edit; list in your final report the commands, RPC methods and README rows you want, and the integrator adds them. `test/support/stand-in.ts`: add cases, do not change existing answers. `examples/notes/fixtures/recording.yaml`: regenerate only if your change makes the recording test fail, and say so. Schemas: additive changes only (new optional fields).
- **No real model call** from a code stream: tests use the stand-in. Measurements with real models are made by the integrator, one at a time, because they share the subscription's rate limits.
- **No build or simulator in your tests** beyond what the existing tests already run.
- Tests first for every negative test the plan names for your part; `npx tsc --noEmit -p .` and the test files you touched must pass before each commit; run the full suite (`npx vitest run`, about 7 minutes) once at the end.
- A study first: before code, write `docs/<milestone>/study-<milestone>.md` in the form of `docs/m7/study-m7.md` (where each part touches the code, conflicts with recorded decisions, questions whose answers change the work, each with a recommendation). Questions go to the owner through the integrator in one batch; go on with your recommendation where the answer is not blocking, and mark what would change.
- Decisions in your number range only, in the form of `docs/decisions/0057-*.md`.
- The project's language rules: English in the repository; the owner's email and personal details never written anywhere.
