# 0202: JSON Schema in the Rust engine: ajv's behaviour, ported for the keywords sherpa uses

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R2, SR-7, 0194). Crate `sherpa-schema`.

## Decision

The Rust engine checks documents against `schemas/` with a port of what ajv 8.20.0 (MIT, Copyright (c) 2015-2021 Evgeny
Poberezkin; the notice is kept in `crates/sherpa-schema/LICENSE-ajv`) does with the options the TypeScript engine gives it
(`Ajv2020`, `allErrors`, `strict`, `strictTypes: false`, `strictRequired: false`, `validateFormats: false`,
`ir/common.schema.json` added). This is the plan's fallback for SR-7 ("an own validator for the schema subset sherpa
uses"), taken at once: what a person sees is an error set, its order and its positions, and those depend on how ajv
generates its code.

ajv compiles a schema into a JavaScript function. The port keeps the two stages: `compile` walks the schema as ajv's code
generator does (the keywords in the order of its rule groups, the type check before them or in the group of its type) and
records what the generated code does; `run` executes it on a document. Decisions ajv takes while generating are taken once,
in the same order, and kept for the process, as the TypeScript engine keeps its ajv instance:

- a `$ref` to a schema without references is inlined, any other is a call of a function compiled once per environment;
  a reference back to a schema still being compiled reads that function's evaluated properties at run time;
- the properties a schema has evaluated, which `unevaluatedProperties` reads, are tracked as ajv tracks them: a set known
  while compiling, or a variable set while validating, merged as `mergeEvaluated` merges them. Where that differs from the
  specification it is kept: the properties of `properties` count whether or not they validated, a `then` or a passing
  `oneOf` branch adds its own only when valid and can lose the ones known before, a key Object.prototype holds counts as
  evaluated when the set is a variable;
- `oneOf` stops at the second passing branch, as its generated code does.

The engine's diagnostics over the errors are ported as they were: `schemaText` for the texts, the composite keywords
(`if`, `allOf`, `anyOf`) left out, repeats removed, and `rangeAt` over the YAML document for the positions
(`Document.getIn` of eemeli/yaml, a missing node reported on its parent).

## How it is checked

`cargo xtask probe schema.validate` asks both engines the C5 corpus: every YAML file of the repository with the schema
its `kind` or its path names, then mutants of them, the data edited where the schemas decide something (a property removed
or added, a value of another type, an enum value or a `kind` swapped, an item repeated, a list emptied) and written back as
YAML, some of them also edited as text. On 2026-12-16: 30,000 requests (seed 2) and 30,000 (seed 3), 0 different; the 3
known gaps of seed 2 are YAML's (0198).

## Known gaps

What the port does not cover is refused with an error that starts `gap(0202)`, never answered differently; the probe counts
these apart. None occurs with the engine's schemas.

- Keywords no schema of the engine uses: `not`, `anyOf`, `contains`, `prefixItems`, `patternProperties`, `dependencies`,
  `dependentRequired`, `dependentSchemas`, `multipleOf`, the dynamic and recursive references, a reference to a root.
- A property or required name Object.prototype holds (`constructor`, `toString`, ...): ajv reads the prototype's.
- Evaluated properties tracked at run time inside an `if` condition, which ajv checks without `allErrors`.
- A string cut inside a surrogate pair, where a pattern or a key reads it; an object that owns `valueOf` or `toString`
  compared by `enum`, `const` or `uniqueItems`.
