# Writing a profile

> **Before the rewrite.** This document describes the TypeScript engine as it was at tag `legacy-final`. It is an input to `docs/rewrite/spec/` and is rewritten at milestone M11 of `docs/rewrite/plan.md`.

A profile (L1 of the ladder) adds one concern to the IR without widening the core: an IR element carries an annotation, and each target's pack says how the annotation becomes code. The core IR says what changes; a profile's annotation says how it is presented. `profiles/motion/` is the one profile of the engine and the example below.

A profile of the project lives in `.sherpa/profiles/<id>/` and wins over a profile of the engine with the same ID. G0's fingerprint covers the engine's profiles only (its `profiles` group): a change to a profile of the project does not change the fingerprint and blocks no role.

## The package

| File | Holds |
| --- | --- |
| `profile.yaml` | The manifest (`schemas/profile.schema.json`) |
| the file `annotation` names | The JSON Schema of what an element carries under `annotations.profiles.<id>` |
| the folder `conformance` names | The conformance cases of the profile |

The manifest of `motion`:

```yaml
sherpa: "0.1"
id: motion
version: 0.1.0
title: Motion
description: Binds a change the core IR declares, such as a move between screens, to a motion token.
appliesTo: [route, transition]            # the kinds of element that may carry the annotation
annotation: annotation.schema.json
inputs:                                   # project files the profile reads
  - { id: tokens, path: .sherpa/tokens/motion.tokens.json, format: dtcg-2025.10 }
constraints:                              # CEL, type bool, over `annotation`, `element` and each input by its id
  - id: tokenExists
    description: The token named exists in the token file and has the type transition.
    expr: annotation.transition in tokens.transitions
lowering:                                 # what every pack must supply before an IR may use the profile
  - { id: motion.tokens, description: "Turns every duration, cubicBezier and transition token into a constant of the target." }
  - { id: motion.route, description: Applies a transition token to a push route. }
  - { id: motion.transition, description: Applies a transition token to the change of view-state a transition makes. }
badge: motion                             # the mark on the element in the Mermaid diagrams
conformance: conformance
```

## Using it in an IR

The file declares the profile, and an element of a kind in `appliesTo` carries the annotation:

```yaml
profiles:
  - {id: motion, version: ^0.1.0}
…
    - id: newNote
      from: NoteList
      to: NoteEdit
      annotations:
        profiles:
          motion: {transition: motion.transition.listToEdit}
```

An annotation never changes what the state machines do: the reference interpreter, the scenarios and the vectors are the same with it and without it. That is the test of whether something is a profile or belongs in the core.

## What the engine checks

`sherpa ir check` (G2 layer 1), for every use:

| Rule | Fails when |
| --- | --- |
| `ladder/unknown-profile` | the profile does not exist, or the file uses it without declaring it under `profiles` |
| `ladder/lowering` | a target of the project has no pack, or its pack lacks one of the lowering rules the manifest names |
| `ladder/applies-to` | the element is not of a kind in `appliesTo` |
| `ladder/annotation` | the annotation is not valid under the annotation schema |
| `ladder/input` | a file under `inputs` does not exist |
| `ladder/constraint` | a CEL constraint of the manifest is not true for the annotation; the message names the constraint |

So an IR cannot use a profile that one of its targets would silently drop. Every use also counts on the ladder that the approver of G2 sees.

## The pack side

A pack supplies each lowering rule under `lowering`, by the rule's ID, as a template of its own or as the template that applies it:

```yaml
lowering:
  motion.tokens: {template: templates/MotionTokens.swift.tpl, path: "Sources/{Module}/MotionTokens.swift"}
  motion.route: {template: templates/Flow.swift.tpl}
  motion.transition: {template: templates/Flow.swift.tpl}
```

A rule with a `path` is a unit of its own for every IR that declares the profile. A rule without one names the template that reads the annotation where it applies.

## Limits today

- **Template data.** The engine prepares the data a template reads for `motion` only (`motion.transitions` from the token file, and `motion` on each route). A new profile is checked in full by the rules above, but its pack templates get its annotation only as it stands on the element (`annotations.profiles.<id>`), and inputs other than a DTCG token file reach the constraints as parsed JSON and the templates not at all. A profile that needs more needs a change of `src/core/generate/view.ts`.
- **Conformance.** The `conformance` folder of `motion` holds no cases, and no pack runs any: the lowering of a profile is verified by the build and by G3's verifier, not by cases of its own.
- **Model-written units.** The implementer sees annotations as part of the slice of the IR it is given; nothing checks that the code it writes honors them.
