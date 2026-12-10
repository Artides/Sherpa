# 0002 Elements, IDs and origins

2026-12-10 · proposed at M0

- Elements are items of YAML sequences and carry `id`, `title`, `description`. A sequence keeps the author's order, gives every element a place in the file for diagnostics, and lets a schema require the three properties uniformly. Rejected: maps keyed by ID (the ID becomes a key, not a property; order is incidental).
- An ID is unique among the elements of its collection (the states of one machine, the nodes of one view). The full address of an element is the path of IDs from the file. Rejected: IDs unique in the whole file, which forces prefixes such as `listStorageNotice` that repeat the path.
- Every top-level element (type, machine, use case, error, screen, route, entry, scenario, operation, requirement) must state its `origin`. A nested element (field, state, transition, node, step) without one has the origin of its container. Rejected: an origin on every nested element, which triples the size of a file and makes authors repeat one decision forty times.
- The type of an origin (`decision`, `rule`, `documentation`, `inference`, `assumption`) is also the type of the assertion the element makes. One field answers both provenance rules of the brief.
- A text of `strings` has `id`, `text` and `description` and no `title`: its text is what a person reads. This departs from "every element has a title".
- Prose lives in `description` and `rationale` only; a description is one line of at most 240 characters.
