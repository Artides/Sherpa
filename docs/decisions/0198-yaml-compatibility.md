# 0198: YAML in the Rust engine: the TypeScript engine's parser, ported

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R1, OD-30). Crate `sherpa-yaml`.

## Decision

The Rust engine reads YAML with a port of the parser the TypeScript engine uses, eemeli/yaml 2.9.1 (ISC licence,
Copyright Eemeli Aro; the notice is kept in `crates/sherpa-yaml/LICENSE-eemeli-yaml`), with the options the engine calls it
with: YAML 1.2, the core schema, `strict`, unique keys. The lexer, the token tree, the composer, the scalar resolvers and
`toJS` are ported line by line, so that what a person sees is unchanged:

- **The data**: the same values; maps become objects whose keys are strings, in JavaScript's order (index-like keys first);
  aliases resolve to their anchor's value, with the library's limit on alias expansions and its error text.
- **The errors and where they are**: the library's error codes in its order, mapped to the engine's rules as before
  (`yaml/duplicate-key`, `yaml/multiple-documents`, `yaml/indentation`, `yaml/syntax`); positions computed as its line
  counter computes them, in UTF-16 code units. A file with an error reads as `{}`, as before.
- **A collection used as a map key** becomes the flow YAML text the library writes for it (`[ a, { b: 1 } ]`).

No other YAML library is used: a different parser would accept or refuse other files, and put errors elsewhere.

## Writing YAML

The Rust engine writes YAML with its own writer, not the library's bytes (OD-30): maps and lists in block style, a
string plain only where nothing could read it as something else (a number, a boolean, `null`, a document marker), a
literal block (`|`, `|-`, `|+`) for text of several lines, and double quotes with escapes otherwise. What counts is that the
data reads back the same: `cargo xtask probe yaml.stringify --n 1000000 --seed 7` writes a million generated values (any
characters, control and astral ones too, index-like keys, numbers at every boundary) and the oracle's parser reads every
one back as the value written.

## Known gaps

What the port does not cover is refused with an error that starts `gap(0198)`, never read differently. The probe counts
these apart. Not one of them occurs in a file the engine writes.

- A collection key that holds a string long enough for the library to fold it, a tag, an alias, a comment, a blank line,
  a lone surrogate, or a document marker at the start of a line.
- An alias inside the collection its anchor names (JavaScript builds a circular structure).

Not ported because the engine's files never use them, and read as plain strings or as YAML 1.2: documents that declare
`%YAML 1.1` (the library switches to its 1.1 schema), and the tags the core schema does not know (`!!binary`,
`!!timestamp`, `!!set`, `!!omap`, `!!pairs`, `!!merge`). Comments are not kept: the engine reads data, and comments
only matter where they move a range or a key, which the port handles.

## Evidence

`cargo xtask probe yaml.parse --n 100000 --seed 7`: the 112 YAML files of the repository (fixtures, packs, the
sample and its records) as they are, then seeded mutations of them (characters YAML gives a meaning to, inserted, deleted
or replacing others). 99,988 answers are the oracle's; 0 differ; 12 are known gaps (10 collection keys long enough to fold,
2 with a tag). A run of 20,000 with another seed gives no difference and no gap. The candidate is about four times faster.
