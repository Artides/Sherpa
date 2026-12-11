# 0039 One script from the recorded interview to G4, and `generate --reuse`

2026-12-11 · closing pass · the first acceptance criterion of the brief

**Context.** The README listed the commands from an interview to G4, and nobody had run them as one piece. The spec side replays a recording; the code side needs what models wrote, and a recording of twenty files of code beside the generated trees would be the same bytes twice.

**Decision.**

- `scripts/demo.sh --by <name>` copies the sample, takes it back to the beginning and runs the whole sequence with the CLI: interview from the fixture, G1, IR writer, G2 and freeze of the four IR files, generation, G3 of every IR on both targets, G4. The approvals are recorded in the copy under the name given; nothing is approved in the repository by the script.
- `sherpa generate --reuse <tree>` takes the files models wrote in another generated tree into the unit cache, by the hash of their inputs as the lock of that tree records it. A file that is not what its lock says is left out. Generation then finds them like any cached unit. The unit key does not contain the version of the IR, so the copy, which freezes its IR files again, has the same keys as the repository.
- The recording gains two answers that repeat, for the reviewers of the code at G3 (the checklist holds; the high-risk review finds nothing): the stand-in's answers, as for the spec side.

**Verified.** Run for real: 10 files taken per target, 0 written by a model, G3 on eight pairs, G4 pass with 26 and 27 tests and 112 observations per target.

**Limits.** The reviews in the demo are the stand-in's, so the demo shows the mechanism of the gates and the real build, not the judgment of the models; that is what the eval suite measures. `--reuse` trusts a key: the same inputs with another pack skill text or model give another key and are not taken.
