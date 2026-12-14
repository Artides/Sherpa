# CEL conformance of the candidate libraries

Runs the cel-spec "simple" conformance suite (v0.25.1, 2,344 tests, as shipped in `@bufbuild/cel-spec` 0.6.2) through `@bufbuild/cel` 0.6.2, `@marcbachmann/cel-js` 8.0.0 and `cel-js` 0.8.2. The decision taken from it is `docs/decisions/0005-cel-library.md`.

```sh
cd docs/m0/cel-conformance
npm install
node harness/run.mjs                        # the tables; writes results/*.json
node harness/run.mjs --fails 400            # plus the failing tests of each library
node harness/reasons.mjs marc-eval core 40  # failures grouped by reason
node harness/probe.mjs                      # type-check and JavaScript boundary probe
```

`results/summary.txt` and `results/probe.txt` are the output of the run of 2026-12-10 on Node 25.9.0. `harness/buf-own-filter.mjs` compares the failures of `@bufbuild/cel` with that project's own list of expected failures; it needs a clone of `bufbuild/cel-es` at `repos/cel-es` beside `harness/`.

How the numbers were taken:

- Every library ran the same tests; an unsupported feature counts as a failure.
- "Protobuf-free" is decided from the test alone: it needs no message type, enum, wrapper or `Any`.
- "Core" leaves out the eight extension files (`bindings_ext`, `block_ext`, `encoders_ext`, `math_ext`, `string_ext`, `proto2_ext`, `optionals`, `macros2`).
- `@marcbachmann/cel-js` ran with `homogeneousAggregateLiterals: false`, `enableOptionalTypes: true` and `unlistedVariablesAreDyn: true`; its defaults are stricter than CEL and score lower.
- A test that expects an error passes on any error that is not a parse error.
- The expressions of the sample IRs were also checked and evaluated with `@marcbachmann/cel-js`: `matches`, `size`, `filter`, `all`, map literals, the conditional and indexing all type-check and evaluate as expected. That probe is not part of the harness.
