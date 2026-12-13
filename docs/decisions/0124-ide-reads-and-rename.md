# 0124 What an IDE reads, and the rename of an element

2026-12-13 · M15 · study §1.6, §1.8, questions 6 and 7. Plan §M15: `ir.refs`, `ir.rename`, `ir.read`. Extends 0047 with `set` by `rename`.

**Decision.**

- **`workspace.state`** (CLI `sherpa workspace`): `status`, with the path and version of each brief and IR file, each IR's view, the last run of each gate from the run logs, every findings file, every approval, every change with its open questions and version, the inbox, the code people write, and a `version` of the whole state.
- **`ir.read {id, view}`** (`sherpa ir read`): the YAML or the Markdown view, with the file's version and the frozen versions.
- **`file.read {path}`** (`sherpa file read`): any file under the root but `.git/` and `.sherpa/cache/`, at most 4 MiB. A link that leaves the root is refused. A file that is not text comes as base64.
- **`ir.refs {id, element}`** (`sherpa ir refs`): the declaration, the references in the file, in the files that require it (`alias.Element`, `uses`), and the prose, each with its file, YAML path, line and whether it is frozen.
- **`ir.rename {id, element, to}`** (`sherpa ir rename`), on a top-level element of a draft (`src/core/ir/rename.ts`). The rename replaces whole words, outside prose, origins, annotations and snapshots. It writes `set` operations with `by: rename` in the file and in the drafts that require it, links the dependents again, and writes the views again. It is refused with `rename/frozen`, `rename/name`, `rename/not-element`, `rename/collision` (the name is taken anywhere in the file, or in a dependent), `rename/ambiguous` (the name also names something deeper) or `rename/frozen-dependent`. It is first tried on a copy of `.sherpa/`: when a check of layer 1 fails afterwards that passed before, it is refused with `rename/breaks` and nothing is written. Refusals exit 5.

**What was checked.** On the sample, renaming `NoteLifecycle` changes the domain and the feature's `uses` and `domain.NoteLifecycle` references. The replay of both files gives the same bytes, and `ir check` passes. The prose that names it is reported. A collision, a nested name, a bad ID, a frozen file and a frozen dependent are refused. In a minor version of the domain, renaming a provided element breaks `version/minor`, so it is refused and the file is unchanged.

**Limits.** Fields, states, nodes and scenarios cannot be renamed. Prose is not changed. Map keys are not read as references.
