# Pack template scope

What a pack's templates read, and the record a unit's `when` reads. Generated from the engine's types by `SHERPA_BLESS=1 cargo test -p sherpa-pack --test scope`. Do not edit.

`file.data` and `element.data` hold IR 1.0 data as `docs/ir-reference.md` describes it, with every expression taken out.

## Scope

| Key | Required | Type | Meaning |
|---|---|---|---|
| `pack` | yes | PackMember | The pack. |
| `project` | yes | ProjectMember | The project on this target. |
| `file` |  | FileMember | The IR file the unit is made from. |
| `element` |  | ElementMember | The element the unit is made from. |
| `item` |  | Item | The language, icon role or composed feature the unit is made per. |
| `app` |  | AppMember | The app facts on this target, for composition units. |
| `profiles` |  | object | Per profile the file declares: its ID, version and parsed inputs. |
| `settings` | yes | map | The resolved `identity` and `project` settings of the target, by name. No machine, person or secret setting is ever here (FS-PACK-09). |
| `stamp` |  | Stamp | What the header prints; present when a unit is written (FS-PACK-13). |

## Unit record (`unit`)

| Key | Required | Type | Meaning |
|---|---|---|---|
| `usesWire` | yes | boolean | The file, or a file it requires directly or not, declares a `bytes`, `timestamp` or `duration`; for a project unit, any file of the plan. |
| `viewTests` | yes | boolean | View tests are on for this target and the file is a feature. |
| `hasHooks` | yes | boolean | The feature declares hooks. |
| `optional` | yes | boolean | The port is optional. |
| `hasInvariants` | yes | boolean | The type has invariants. |
| `delivery` | yes | string | `app`, `library` or `none` for the composition on this target. |
| `hasIcon` | yes | boolean | The app has a bound icon. |
| `hasLaunchMark` | yes | boolean | The app's launch screen has a mark. |
| `hasPrivacy` | yes | boolean | The app has data uses or required-reason uses on this target. |
| `declares` | yes | map of list of string | Each kind the app's lowered capabilities and data declare, with its sorted values. |

## Definitions

### AppMember

The app facts on one target (FS-IR-60).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `name` | yes | string | Its name. |
| `languages` | yes | list of string | The languages of its string catalogs, sorted. |
| `ports` | yes | map of PortMember | Its wired ports, by alias. |
| `capabilities` | yes | list of Lowered | Each capability its ports need, lowered by the pack (FS-PACK-39). |
| `data` | yes | list of DataMember | Each data kind its ports use, lowered by the pack. |
| `declares` | yes | map of list of string | What the lowered capabilities and data declare, by kind, sorted and without duplicates. |
| `icon` | yes | map of string | Its icon's `png` assets, by role. |
| `launch` |  | LaunchMember | Its launch screen. |

### DataMember

A data kind a port uses, with what the pack lowers it to.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `name` | yes | string | The neutral kind. |
| `declares` | yes | map of list of string | What it declares, by kind. |
| `leaves` | yes | boolean | Whether it leaves the device. |
| `linked` | yes | boolean | Whether it is linked to the person. |
| `tracking` | yes | boolean | Whether it is used for tracking. |

### ElementMember

The element a unit is made from.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Its ID. |
| `path` | yes | string | Its JSON Pointer in the file. |
| `variant` |  | string | The variant of a tagged element, such as `entity`, `value` or `enum` for a type. |
| `data` | yes | any | Its data, as in `file.data`, inside its variant when it has one. |

### FileMember

The IR file a unit is made from.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Its ID. |
| `kind` | yes | string | Its kind. |
| `version` | yes | string | Its version. |
| `requires` | yes | list of Requirement | Its requirements, resolved. |
| `data` | yes | any | Its data in IR 1.0 terms (`docs/ir-reference.md`), with every expression taken out: a constant an expression fixes is there as its value (FS-PACK-09). |

### FileRef

An IR file of the plan, as the project lists it.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Its ID. |
| `kind` | yes | string | Its kind. |
| `version` | yes | string | The version generated. |
| `requires` | yes | list of Requirement | Its requirements, resolved. |

### Item

What a unit is made per, besides an element.

- `language`: A language of a string catalog or an app.
- `role`: An icon role of an app with a bound icon.
- `alias`: A feature a composition composes.

### LaunchMember

The launch screen.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `background` | yes | string | The path of its colour token. |
| `mark` |  | string | Its mark's `png` asset. |

### Lowered

A capability or data kind with what the pack lowers it to.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `name` | yes | string | The neutral name. |
| `declares` | yes | map of list of string | What it declares, by kind. |
| `purpose` | yes | map of string | The text the person is shown, by language. |

### PackMember

The pack, as a template sees it.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `target` | yes | string | The target it serves. |
| `version` | yes | string | Its version. |
| `platform` | yes | map | Its `platform` values, by key, without `words` and `names`. |

### PortMember

A wired port.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `ir` | yes | string | Its ID. |
| `scope` | yes | string | `app` or `feature`. |
| `consumers` | yes | list of string | The composed features that get it, by alias. |
| `module` |  | string | Its module on this target; absent when it has none. |
| `optional` | yes | boolean | Whether it is optional. |

### ProfileMember

A profile a file declares.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Its ID. |
| `version` | yes | string | Its version. |
| `inputs` | yes | map | Each input, as parsed data. |

### ProjectMember

The project on one target.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `targets` | yes | list of string | Every target of the project, sorted. |
| `viewTests` | yes | boolean | Whether view tests are on for this target. |
| `files` | yes | list of FileRef | The IR files of the plan, by ID. |

### Requirement

A requirement with its alias resolved to the provider.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `alias` | yes | string | The alias the file uses. |
| `ir` | yes | string | The provider's ID. |
| `kind` | yes | string | The provider's kind. |
| `version` | yes | string | The provider's version. |

### Stamp

What the header prints (FS-PACK-13).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `ir` | yes | string | The IR's ID, or `project`. |
| `version` |  | string | The IR's version; absent for a project unit. |
| `unit` | yes | string | The unit's ID. |
| `key` | yes | string | The first 12 hexadecimal digits of the unit key. |
| `pack` | yes | string | `<target>@<version>` of the pack. |
