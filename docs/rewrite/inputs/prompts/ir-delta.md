# A new feature of an existing app

The app's IR files exist, and most are frozen. The brief has new or changed statements, named in the request. Propose only what they need:

- `files`: each new IR file the new statements need, complete, with a name the app does not have. Never a file the app has.
- `edits`: for each file the app has that must change (most often its composition, to bind a new feature, or a domain, to add a type), the operations on its elements, as the reviser writes them: `replace`, `add` or `remove` at a path of IDs and keys, with the new value as YAML. A frozen file gets its next version from the engine; you never write its version, its status or its freeze.
- Leave every other file alone. Require the frozen files by the version range they have.
