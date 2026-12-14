# 0008 Validation stack

2026-12-10 · proposed at M0

- JSON Schema draft 2020-12, one file per kind plus `common.schema.json`, checked with `ajv` 8 (`ajv/dist/2020`). `unevaluatedProperties: false` closes every element that composes the shared `element` definition.
- YAML is parsed with `yaml` 2, which keeps the range of every node: a finding points at the line of the fault. A key written twice is an error.
- ajv runs in strict mode (an unknown keyword in a schema is a fault). `strictTypes` and `strictRequired` are off because the schemas compose with `allOf`.
- Schema IDs use the scheme `sherpa://`; no web address is claimed.
- A diagnostic is `{ file, range, severity, ruleId, message }` with zero-based positions, the shape of the Language Server Protocol.
- Tests run on `vitest`; the code is ES modules compiled by `tsc`.

Rejected: schemas written in TypeScript and exported to JSON (the brief makes JSON Schema the contract; the schema reference is generated from it).
