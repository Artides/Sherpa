# Platform pack format (proposal, M0)

> Superseded where it differs by `docs/packs.md`, which describes the pack format as built at M2.

A pack is what turns a frozen IR into the code of one target. It lives in the app's repository at `.sherpa/packs/<target>/`, is written by people and changes only through G0. The engine ships two, `ios` (SwiftUI) and `android` (Jetpack Compose), which `sherpa init` copies into a project.

```
.sherpa/packs/ios/
  pack.yaml            the manifest (schemas/pack.schema.json)
  templates/           templates for what a program writes: types, enums, errors, route
                       tables, string keys, token constants, port interfaces, fakes, tests
  lowering/            one template per profile rule the pack supports
  rules/               atomic rules with IDs, checked by programs or by the verifier
  skills/              idioms, accessibility, localization: one checklist item per verifier call
  marks.schema.json    the L3 marks this target accepts
  architecture.yaml    which unit may import which
  adapter/             build, test, lint and format entry points
```

## The manifest

| Field | Says |
| --- | --- |
| `target`, `version` | The name used in `--target` and in `generated/<target>/`; the pack's semantic version, part of every cache key. |
| `platform` | Pinned versions (OS, SDK, language, toolchain). A change re-fetches documentation sources and re-verifies the assertions that cite them. |
| `units` | How IR elements become generation units: the kind of element, the path of the file under `generated/<target>/`, who writes it (`template` or `model`) and which test templates apply. |
| `lowering` | A template for each profile rule (`motion.route`, `motion.tokens`). An IR may use a profile only if every target's pack lists all its rules. |
| `marks` | The schema of the L3 marks of this target. |
| `adapter` | The commands for build, test, lint, format and static analysis: a program and its arguments, no shell. Only the adapter reads secrets. |
| `dependencies` | The allowlist. G3 fails on a build file that names anything else. |
| `names` | Regular expressions for this platform's API names. G2 refuses an L0 element that contains one. |
| `rules`, `skills`, `architecture` | Folders and file checked at G3. |

## Units

| IR element | Unit | Writer |
| --- | --- | --- |
| domain type, enum, error | one file each | template |
| domain state machine | one file | template |
| use case | one file | model |
| screen view-state (fields, derived, machine) | one state-holder file | template for the declarations, model for nothing else: the machine is data |
| screen view | one view file | model |
| navigation | one route table | template |
| strings | one string table per language | template |
| port | interface, fake and contract tests | template |
| composition | app entry and wiring | template |
| profile input (tokens) | constants | template (lowering) |

Templates come before models: in the sample only use cases and views need the implementer. The state holder is generated because the IR's machine is total and has no gap to fill; this is to be confirmed at M2 on real SwiftUI.

## Tests

Each pack turns scenarios and vectors into native tests with templates: one state-holder test per scenario step (the same vectors on both targets, which is what G4 compares), contract tests per port run against the fake and the native module, and a view test that the nodes of the IR exist with their IDs. A model writes a test only when no template fits, in a context separate from the implementer's.

## Lowering rule

A lowering rule is a template with a declared input (the annotation, the profile's resolved inputs, the annotated element) and a declared output (a unit or a fragment inserted at a named point of a unit). It may read L3 marks. It may not change what the annotated element does: G4 runs the same vectors with and without the profile applied.

## Not decided

The template language, the format of `architecture.yaml` and of a rule file, and how a pack declares the regions of a model-written unit for minimal-diff mode. They are settled at M2 with the first real pack and recorded in `docs/decisions/`.
