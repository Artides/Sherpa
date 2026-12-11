# 0031 What the first real runs changed in the probe

2026-12-11 · proposed at M4 · from six real G2 runs on the feature and four on the composition

**Context.** Until M4 the implementer-proxy probe had only met a stand-in. With the real model it raised about twenty blocking questions per run, most of them about the engine and not about the IR.

**Decision.**

- **A page of semantics** (`prompts/ir-semantics.md`) says how an IR is read: which transition wins, what an ignored event does, when effects run, how a use case ends, what a composition is. It is what the reference interpreter does, and it goes to the probe, the IR writer and the implementer. It is part of the key of every model-written unit: changing it makes them stale.
- **Numbered steps.** The probe is given each scenario as numbered steps (0 is the start) and answers under a schema whose `screen` and `state` are enums of the file. Predictions are compared by step number. Before, free text in `state` made every scenario look ambiguous.
- **The bound texts.** The asset files an IR binds (the string catalog, tokens), of the file and of the files it requires, are part of what the reviewers read.
- **Own elements only.** A guess blocks when it names an element of the file under review. A question about a file this one requires goes to the approver as advice: that file passed its own gate.
- **No probe without an implementer.** A composition is not probed for a target whose pack writes it with programs alone; the layer says so.

**What the real probe found that was real.** A notice that could show in a state where its only action was ignored; an error notice with no way forward on two screens; a `back` route with nothing below it; whether a reload clears a failure (settled by the page, dismissed by a person after two rounds).

**Limits.** The probe is two readings by one model per target. It found no ambiguity in the final feature, which shows the two readings agree with the interpreter, not that every reader would.
