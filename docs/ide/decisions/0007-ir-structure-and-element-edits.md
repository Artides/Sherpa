# 0007: The IR view reads the structure from the YAML served, and a person edits one element at a time

**Status:** accepted for I4, 2026-12-14 (the IDE's own choice inside plan 7.5; the owner chose how older versions are read).

## Context

Plan 7.5 asks for an outline, element chips, findings in the margin, and an edit of one element of a draft turned into
`ir.edit` operations. The engine gives the YAML (`ir.read`) and applies operations whose `at` is an address of keys and item
IDs (`src/core/spec/reviser.ts`, `resolve`), but no structure projection (F-17). `ir.read` serves only the working file
(F-16).

## Decision

- **Structure.** `ide-core/src/yaml.rs` parses the YAML the engine served, with positions (`saphyr-parser`, MIT OR
  Apache-2.0), into elements: the top-level keys (sections), every list item with an `id`, and every key under them. Each
  element has the address `ir.edit` resolves, the line a reveal lands on, and the span of its value. The Structure tab
  lists sections and items. The IDE never writes the file.
- **Edit.** The side buffer holds the text of one element's value, sliced from the served text by character position and
  dedented. Apply sends one `replace` at that address with `base` (the file version `ir.read` gave), then `ir.check`. Nothing
  is sent for an unchanged buffer or text that is not YAML; an edit the engine refuses leaves the buffer as typed.
- **Older versions** (the owner's choice, 2026-12-14): read with `file.read` at `.sherpa/ir/frozen/<id>/<version>.yaml`,
  read-only, until `ir.read {version}` exists (F-16).
- **Graphs** (the owner's choice, 2026-12-14): nodes and edges read back from the Mermaid text and listed; drawn in I7 (F-18).

## Verified

`ide-core/src/yaml.rs` tests: the four IR files of the sample parse whole, and every element's text reads back as YAML.
`ide-core/tests/ir_live.rs`: an element edit is applied by the real engine, the draft replays, and the file-write audit finds
no file written by the IDE.

## Alternatives refused

- **Edit the whole file and diff it into operations:** a whole-file edit invites changes the engine would record as one
  person's act across many elements, and the diff from text to element operations is a guess.
- **Re-serialise the parsed value for the buffer:** loses the person's comments and the file's style.
- **Wait for F-17:** the outline is the main navigation of the IR view; parsing what was served writes nothing and goes when
  the engine projects it.
