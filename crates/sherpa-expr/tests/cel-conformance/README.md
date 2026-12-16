# cel-conformance test data (FS-EXPR-40)

The files in `testdata/` are the simple conformance suites of
[cel-expr/cel-conformance](https://github.com/cel-expr/cel-conformance), copied unmodified.

- Release: `v0.1.0`
- Commit: `ba9e74137108323a01b04d977f781f9ee147b61b`
- Licence: Apache-2.0, in `LICENSE`.

`exclusions.txt` lists the tests the CEL profile leaves out, one per line: the test's
`file/section/test`, the rule of `docs/rewrite/spec/03-expressions.md` that excludes it, and the
refusal that shows it. It is written by `cargo xtask cel-conformance --bless` and checked by
every run: a test the profile covers can never be listed. Changing the pinned release or the CEL
library is accepted only with the run green.
