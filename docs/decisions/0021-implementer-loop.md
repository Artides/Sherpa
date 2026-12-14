# 0021 The implementer: one call per unit, then a repair loop with engine-owned tools

2026-12-10 · decided at M2

- First writing: one call per model unit, structured output, no tools. The implementer sees its slice of the IR, the stub, the files programs wrote for the same IR and the IRs it requires, and the stubs of the other model units. It never sees a test. It answers with the file or with a spec gap.
- Then the engine checks the IR as a whole: formatter, the checks a program can run without building (placeholder and forbidden patterns, allowed imports, public declarations against the stub, trace marks, header), linter, build, tests. The first stage that fails ends the check.
- Repair: a tool loop per IR and target. Tools: `read_file` (inside `generated/<target>` only), `write_unit` (only the model units of this IR; everything else is refused), `check`, `report_spec_gap`, `report_test_defect`. A failed check is an attempt: three for the implementer, two for the escalation implementer, then a person. A loop that ends without asking for a check is checked by the engine.
- A spec gap or a test defect stops the IR; IRs that require it are skipped, the others go on.
- The implementer has no shell, no network and no path outside its units. `native/`, the IR, the tests, the packs and the rules are not writable by any model role.
