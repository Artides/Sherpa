# 0044 What the first real run of the interviewer and the IR writer changed

2026-12-11 · closing pass · until now the spec side of the sample had only met a stand-in

**What ran.** On an empty copy of the sample, with Opus 5.5 through the subscription: the interviewer asked seven questions and wrote a brief with no finding of the deterministic layer; G1 found a real contradiction between two statements (one error per operation, and a second error), which came from a loose answer of mine and which I fixed in the brief as its author; the IR writer was refused after three attempts with nine errors; after the changes below it wrote four valid files at the second attempt.

**What was wrong, and it was not the model.**

- **The hash of an asset.** The writer is told not to write it, the schema requires it, and a file that fails its schema is not part of the workspace, so the pass that fills hashes never saw the file, and nothing that requires the file could find it. Four of the nine errors. `writeLinks` now first gives a hash to any asset of a draft that lacks one, reading the YAML alone.
- **The catalog of texts.** The writer invents the keys of the texts, and the catalog that must hold a text for each was a file it could not write. With the stand-in the catalog and the recorded answer already matched. The writer now writes the catalog too, as `strings/<name>.csv`, the one file outside `.sherpa/ir` it may write, and it is shown the asset files the project has.
- **Rules nobody had told it.** That an invariant reads its value under the name of the type and not `self`; the shape of the ladder entry of a port; that a file is named by its `id`. Three sentences in the writer's prompt. They are not in `ir-semantics.md`, which is also part of the implementer's prompt: a sentence there made every model-written unit of the sample stale, and I took it back.

**Two defects of the gates the real G3 found on the way.**

- Layer 2 of G3 counted the stored findings of every layer, so a finding of the risk-based review that the author had accepted and the module's owners had fixed stopped the gate before the review could read the new code.
- A person's decision on a finding of G3 looked for the decision log of an IR named `<ir>@<target>` and found none.

**Where it stands.** The real G2 of the domain file stops at the probe with five blocking questions (who sets the ID at the first save, when invariants are enforced, how a draft comes to be). They are questions about the design of that IR, and answering them is the rounds between author and reviewer, which nobody has gone through. The other three files wait for the domain to be frozen. So no IR written by a real model has been frozen, and the sample in the repository is still the one written with the stand-in.

**Why the sample was not replaced.** The plan was to replace it if the real run reached four frozen files. It did not; and the IDs the writer chose (`note`, `notes`, `notes-app`) differ from the sample's, which the tests, the recording, the modules people own and the host apps all name.

**Cost.** The copy's log holds 78 calls for $5.59 at API prices, of which the five calls of the IR writer are $5.36: about a dollar and six minutes for each attempt, with some 50,000 output tokens.
