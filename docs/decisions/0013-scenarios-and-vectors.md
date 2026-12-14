# 0013 Scenarios start at any screen; vectors are what the interpreter records

2026-12-10 · accepted (repository owner, in session)

A scenario starts at an entry point or at any screen with given parameters, so that an error unreachable from the entry (`NotEditable`) still has a scenario. G2 layer 1 asks for a scenario per use case and per error. At freeze the reference interpreter runs every scenario and its step records (screen, state, view-state, visible nodes, port calls) are the test vectors, in `.sherpa/tests/<ir>/<version>/vectors.json`, in a language-neutral JSON. A domain or port IR gets vectors of its machines: every (state, event) pair and its outcomes.

Not built: vectors of single CEL expressions with generated inputs, the mutation score of scenarios, the yes/no read-back.
