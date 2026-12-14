# 0019 Programs write what has no expression in it; a model writes the rest; the vectors judge

2026-12-10 · decided at M2 · revises `docs/m0/pack-format.md`, which had a template write state holders

- The engine has no translator from CEL to a target language. A translator per language is a compiler to build and keep correct for every pack, and M2 is one slice.
- A pack's templates write everything that holds no expression: types, error enums, port protocols, fakes, contracts of screens (state, events, nodes, the protocol of the state holder), navigation, strings, motion tokens, the package manifest and every test.
- A model writes the units that hold expressions: invariants, state machines, use cases, state holders and views. Each starts from a stub the pack renders: the declarations other files and the tests are written against, with no behavior. The stub is the unit's contract: a program checks that the model kept every public declaration and added none.
- Tests are data-driven. The engine copies the frozen vectors into the test bundle, and a template-written test replays every scenario step by step and compares state, fields, derived values, visible nodes, port calls and the navigation stack with what the reference interpreter recorded. A model cannot weaken a test: it never writes one.
- A unit a model writes marks each IR element it implements with `// sherpa:<id>`. The marks give the traceability report its lines and minimal-diff mode its regions.
- Consequence: generated logic is exactly as right as the scenarios are thorough. A branch no scenario and no invariant vector reaches is unverified. M1's open question on the mutation score of scenarios matters more now.
