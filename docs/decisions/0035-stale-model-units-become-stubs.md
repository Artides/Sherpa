# 0035 A model-written file whose inputs changed stands as its stub

2026-12-11 · proposed at M4 · found by the first real regeneration of two IR files at once

**Context.** `generate` writes what programs write for every IR first, then goes through the IR files in order and lets the implementer write the rest, building the whole tree after each. When the feature IR gained two nodes, the templates of the feature (its enums) were written again at once, the state holder a model had written for the old feature no longer compiled, and the build failed while the *domain* was being generated: five model attempts were spent on an error in a file they could not touch.

**Decision.** When programs write their files, a model-written file whose inputs changed is replaced by its stub, and the old file is set aside under `.sherpa/cache/previous/<target>/`. A stub always compiles against the templates beside it. When the unit's turn comes, the implementer is given the file set aside as the previous file, as before, and it is removed once the unit passed its check. A file written for the current inputs, a stub, and a file someone changed by hand are left alone.

**Consequence.** Between a change of an IR and the generation of that IR, its changed units are stubs that fail at run time, not old code that may or may not compile. G3 and G4 refuse stubs, so nothing passes a gate in that state.

**Limits.** The file set aside is in the per-machine cache: on another machine the implementer starts from the stub alone, and minimal-diff mode has nothing to compare with. A check that fails on a file of another IR still costs the attempts of the IR being generated; this decision removes the cause seen, not the loop.
