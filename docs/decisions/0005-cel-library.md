# 0005 CEL library: @marcbachmann/cel-js

2026-12-10 · proposed at M0

Pinned at exactly 8.0.0 (MIT, no dependencies). Measured on the cel-spec conformance suite v0.25.1 (2,344 tests; see `docs/m0/cel-conformance/`):

| Library | All tests | Core, protobuf-free (1,104) | Type-check before evaluation |
| --- | --- | --- | --- |
| `@bufbuild/cel` 0.6.2 | 80.8% | 97.6% | No: the checker is not exported and handles constants and identifiers only |
| `@marcbachmann/cel-js` 8.0.0 | 48.5% | 88.5% | Yes: `check` returns the type or an error with a range |
| `cel-js` 0.8.2 | 17.7% | 35.2% | No |

The brief asks to choose by conformance results and requires the core to type-check every expression. The most conformant evaluator cannot type-check, so the choice goes to the one that can. Its failures on core tests are in areas the IR can avoid or the core can guard: timestamp and duration range errors and conversions, ordering of bytes, maps with non-string keys, dotted variable names, protobuf messages (none).

Guards: the version is pinned; the conformance harness stays in the repository and runs on every upgrade (through G0 once it exists); the IR restricts CEL to the subset the library passes, and G2 refuses expressions outside it.

Rejected: `@bufbuild/cel` with a type-checker of our own over its AST (a second implementation of CEL typing to maintain); both libraries side by side (two semantics).

Reopen if `@bufbuild/cel` exports a complete checker.
