# IR 1.0 field reference

Generated from the engine's typed model by `SHERPA_BLESS=1 cargo test -p sherpa-ir --test schemas`. Do not edit.

## domain file

| Key | Required | Type | Meaning |
|---|---|---|---|
| `sherpa` | yes | string | The format version, `"1.0"`. |
| `kind` | yes | `"domain"` | The kind of the body. |
| `id` | yes | string | The IR ID. |
| `version` | yes | Version | The version. |
| `status` | yes | Status | Draft or frozen. |
| `title` | yes | string | One line, 1–80 characters. |
| `description` | yes | string | One line, 1–240 characters. |
| `rationale` |  | string | Why the file is so. |
| `origin` | yes | list of Origin | Where it comes from. |
| `requires` | yes | list of Requirement | The files it requires. |
| `provides` | yes | list of string | The nameable elements other files may name. |
| `profiles` |  | list of ProfileUse | Profiles used. |
| `assets` |  | list of Asset | L2 assets. |
| `ladder` |  | list of LadderEntry | Why elements sit above L0. |
| `variances` |  | list of Variance | Declared differences between targets. |
| `risk` | yes | Risk | How risky the file is. |
| `citations` |  | list of Citation | Quoted documentation. |
| `assumptions` |  | list of Assumption | Unverified statements. |
| `frozen` |  | Frozen | Written by the freeze. |
| `types` | yes | list of TypeDef | Its types. |
| `lifecycles` |  | list of Lifecycle | Lifecycles of its entities. |
| `errors` |  | list of Fielded | Its errors. |
| `events` |  | list of Fielded | Its events. |

## port file

| Key | Required | Type | Meaning |
|---|---|---|---|
| `sherpa` | yes | string | The format version, `"1.0"`. |
| `kind` | yes | `"port"` | The kind of the body. |
| `id` | yes | string | The IR ID. |
| `version` | yes | Version | The version. |
| `status` | yes | Status | Draft or frozen. |
| `title` | yes | string | One line, 1–80 characters. |
| `description` | yes | string | One line, 1–240 characters. |
| `rationale` |  | string | Why the file is so. |
| `origin` | yes | list of Origin | Where it comes from. |
| `requires` | yes | list of Requirement | The files it requires. |
| `provides` | yes | list of string | The nameable elements other files may name. |
| `profiles` |  | list of ProfileUse | Profiles used. |
| `assets` |  | list of Asset | L2 assets. |
| `ladder` |  | list of LadderEntry | Why elements sit above L0. |
| `variances` |  | list of Variance | Declared differences between targets. |
| `risk` | yes | Risk | How risky the file is. |
| `citations` |  | list of Citation | Quoted documentation. |
| `assumptions` |  | list of Assumption | Unverified statements. |
| `frozen` |  | Frozen | Written by the freeze. |
| `owner` | yes | Owner | Who writes the modules. |
| `optional` |  | boolean | A hook with a contract: a target may have no module. |
| `implementations` |  | map of Implementation | The module of each target. |
| `types` |  | list of TypeDef | Types of the port's own. |
| `operations` | yes | list of Operation | Its operations. |
| `errors` |  | list of Fielded | Its errors. |
| `events` |  | list of Fielded | Events it pushes to its users. |
| `protocol` | yes | Protocol | When each operation may be called. |
| `capabilities` |  | list of CapabilityUse | Platform capabilities it needs. |
| `data` |  | list of DataUse | Data it uses. |

## feature file

| Key | Required | Type | Meaning |
|---|---|---|---|
| `sherpa` | yes | string | The format version, `"1.0"`. |
| `kind` | yes | `"feature"` | The kind of the body. |
| `id` | yes | string | The IR ID. |
| `version` | yes | Version | The version. |
| `status` | yes | Status | Draft or frozen. |
| `title` | yes | string | One line, 1–80 characters. |
| `description` | yes | string | One line, 1–240 characters. |
| `rationale` |  | string | Why the file is so. |
| `origin` | yes | list of Origin | Where it comes from. |
| `requires` | yes | list of Requirement | The files it requires. |
| `provides` | yes | list of string | The nameable elements other files may name. |
| `profiles` |  | list of ProfileUse | Profiles used. |
| `assets` |  | list of Asset | L2 assets. |
| `ladder` |  | list of LadderEntry | Why elements sit above L0. |
| `variances` |  | list of Variance | Declared differences between targets. |
| `risk` | yes | Risk | How risky the file is. |
| `citations` |  | list of Citation | Quoted documentation. |
| `assumptions` |  | list of Assumption | Unverified statements. |
| `frozen` |  | Frozen | Written by the freeze. |
| `useCases` | yes | list of UseCase | Its use cases. |
| `errors` |  | list of FeatureError | Its errors. |
| `screens` | yes | list of Screen | Its screens. |
| `navigation` | yes | Navigation | Entries, routes and exits. |
| `strings` |  | Strings | Text keys and their catalog. |
| `scenarios` | yes | list of Scenario | Its scenarios (written even when empty). |
| `nonFunctional` |  | list of NonFunctional | Requirements measured outside the IR. |
| `discretion` |  | list of Discretion | Where an implementer may choose. |
| `hooks` |  | list of Hook | Neutral hooks. |

## composition file

| Key | Required | Type | Meaning |
|---|---|---|---|
| `sherpa` | yes | string | The format version, `"1.0"`. |
| `kind` | yes | `"composition"` | The kind of the body. |
| `id` | yes | string | The IR ID. |
| `version` | yes | Version | The version. |
| `status` | yes | Status | Draft or frozen. |
| `title` | yes | string | One line, 1–80 characters. |
| `description` | yes | string | One line, 1–240 characters. |
| `rationale` |  | string | Why the file is so. |
| `origin` | yes | list of Origin | Where it comes from. |
| `requires` | yes | list of Requirement | The files it requires. |
| `provides` | yes | list of string | The nameable elements other files may name. |
| `profiles` |  | list of ProfileUse | Profiles used. |
| `assets` |  | list of Asset | L2 assets. |
| `ladder` |  | list of LadderEntry | Why elements sit above L0. |
| `variances` |  | list of Variance | Declared differences between targets. |
| `risk` | yes | Risk | How risky the file is. |
| `citations` |  | list of Citation | Quoted documentation. |
| `assumptions` |  | list of Assumption | Unverified statements. |
| `frozen` |  | Frozen | Written by the freeze. |
| `app` | yes | App | The app. |
| `features` | yes | list of ComposedFeature | The features composed. |
| `entry` | yes | AppEntry | Where the app starts. |
| `wiring` |  | list of Wiring | Which instance of each port each feature gets. |
| `navigation` |  | list of Link | How features reach each other. |
| `scenarios` |  | list of Scenario | Journeys through the app (FS-IR-86). |

## Definitions

### Accessibility

Accessibility of a node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `label` |  | string | A text key read instead of the visible text. |
| `labelArgs` |  | map of string | The label's placeholders. |
| `hint` |  | string | A text key of a hint. |
| `announce` |  | boolean | Whether a change is announced. |

### ActionNode

An `action` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `text` | yes | string | Its text key. |
| `role` | yes | Role | What kind of action it is. |
| `send` | yes | Send | The event it sends. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `enabledWhen` |  | string | Usable only while this holds. |
| `accessibility` |  | Accessibility | What assistive technology says. |

### Annotations

Annotations: aspects that change no behaviour.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `profiles` |  | map | Profile annotations by profile ID; their schemas are the profiles' own. |
| `assets` |  | list of AssetBinding | Asset bindings (L2). |
| `marks` |  | map | Marks by target (L3); their schemas are the packs' own. |

### Answer

An answer.

- `returns`: A constant of the output type.
- `fails`: An error the operation raises.

### App

The app (FS-IR-57).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `name` | yes | string | Its name as the person reads it. |
| `targets` | yes | list of string | The targets it is built for. |
| `icon` |  | Icon | Its icon. |
| `launch` |  | Launch | Its launch screen. |

### AppEntry

Where the app starts.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `to` | yes | string | `alias.Entry`. |
| `with` |  | map of string | The entry's params. |

### ApplyStep

An `apply` step.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `machine` | yes | string | `alias.Lifecycle`. |
| `event` | yes | string | An event of the lifecycle. |
| `to` | yes | string | The value the event is applied to. |
| `as` | yes | string | The name the changed value is bound to. |
| `else` | yes | string | The feature error it ends with when the lifecycle has no transition. |

### Asset

An asset (FS-IR-80).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `path` | yes | string | Its path in the project. |
| `format` | yes | AssetFormat | Its format. |
| `formatVersion` | yes | string | The version of the format. |
| `hash` | yes | string | The hash of its bytes, written by the engine. |
| `manifest` |  | string | The path of its manifest. |

### AssetBinding

An element's binding to an asset.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `asset` | yes | string | The asset's ID. |
| `bindings` | yes | any | What the element takes from it; the asset's format says the form. |

### AssetFormat

An asset format.

One of `rive`, `lottie`, `dtcg`, `strings`, `vector`, `png`.

### Assumption

An unverified statement.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Its ID in the file. |
| `statement` | yes | string | The statement. |

### Back

A `back` step: no keys.

A object.

### CallStep

A `call` step.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `operation` | yes | string | `alias.operation`. |
| `with` |  | map of string | Its inputs. |
| `as` |  | string | The name its result is bound to. |
| `errors` | yes | map of string | Each error the operation raises, mapped to a feature error. |

### CallThread

Where an operation may be called.

- `any`: Any thread.
- `main`: The main thread only.

### Capability

The closed neutral set of capabilities.

One of `motion`, `location`, `camera`, `microphone`, `photos`, `contacts`, `calendar`, `health`, `notifications`, `network`, `local-network`, `bluetooth`, `biometrics`, `speech`, `background.fetch`, `background.processing`, `background.location`, `background.audio`, `background.after-restart`.

### CapabilityUse

A capability the port needs (FS-IR-37).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `capability` | yes | Capability | The capability. |
| `purpose` | yes | map of string | The text the person is shown, by language. |
| `required` |  | boolean | Whether the app cannot work without it. |

### CheckStep

A `check` step: `expr`, or `value` with `type`.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `expr` |  | string | A `bool` expression. |
| `value` |  | string | A value whose type's invariants must hold. |
| `type` |  | string | The type whose invariants are checked. |
| `else` | yes | string | The feature error it ends with otherwise. |

### Citation

Quoted documentation.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | Its ID in the file. |
| `url` | yes | string | Where it was read. |
| `version` | yes | string | The version of what was read. |
| `excerpt` | yes | string | The words quoted. |
| `retrieved` | yes | string | When it was read. |
| `snapshot` |  | string | The path of a stored copy. |

### CompletionThread

Where an operation completes.

- `caller`: The caller's thread.
- `main`: The main thread.

### ComposedFeature

A composed feature.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `feature` | yes | string | The alias of a required feature file. |

### Condition

A named boolean expression: an invariant, a precondition, a postcondition.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `expr` | yes | string | A CEL expression of type `bool`. |

### Criterion

A measurable criterion.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `metric` | yes | string | What is measured. |
| `operator` | yes | Operator | How it compares. |
| `value` | yes | number | The bound. |
| `unit` | yes | string | The unit. |
| `appliesTo` |  | list of string | Elements it applies to. |

### DataKind

The closed neutral set of data kinds.

One of `name`, `email`, `phone`, `address`, `location.precise`, `location.coarse`, `health`, `fitness`, `financial`, `contacts`, `user-content`, `photos`, `audio`, `browsing`, `search`, `identifiers.user`, `identifiers.device`, `purchases`, `usage`, `diagnostics`, `other`.

### DataUse

A use of data (FS-IR-37).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `kind` | yes | DataKind | The kind of data. |
| `leaves` | yes | boolean | Whether it leaves the device. |
| `linked` | yes | boolean | Whether it is linked to the person. |
| `tracking` | yes | boolean | Whether it is used for tracking. |

### Derived

A derived value.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `type` | yes | string | Its type. |
| `expr` | yes | string | How it is computed. |

### Discretion

A zone where an implementer may choose.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `scope` | yes | list of string | Elements of the file. |
| `bounds` | yes | list of string | What bounds the choice. |

### Effect

An effect a transition or a state entry asks for (FS-IR-45).

- `run`: Runs a use case.
- `navigate`: Follows a route.
- `exit`: Leaves the feature through an exit (FS-IR-45).

### Entity

An entity.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `identity` | yes | string | The field a store finds it by. |
| `fields` | yes | list of Field | Its fields. |
| `invariants` |  | list of Condition | What every value keeps. |

### Entry

An entry.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `screen` | yes | string | The screen it opens. |
| `params` | yes | list of Field | The params it takes: the screen's. |

### EnumType

An enum type.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `values` | yes | list of Meta | Its values. |

### Event

An event a machine handles.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `params` |  | list of Field | What it carries. |

### Exit

An exit.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `from` | yes | string | The screen it leaves from. |
| `params` | yes | list of Field | What it hands over. |

### ExitEffect

An `exit` effect.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | An exit of the feature. |
| `with` |  | map of string | Its params. |

### Expect

What must be seen.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `screen` | yes | string | The screen on top. |
| `state` | yes | string | Its state. |
| `where` |  | string | A `bool` over its fields and derived values. |
| `visible` |  | list of string | Nodes shown. |
| `hidden` |  | list of string | Nodes not shown. |

### FailureEffect

What a failed call leaves behind.

- `none`: Nothing changed.
- `partial`: Some of the work happened.
- `unknown`: The caller cannot know.

### FeatureError

A feature error (FS-IR-43).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `fields` |  | list of Field | Its fields. |
| `handling` | yes | Handling | What the person can do about it. |
| `outcome` | yes | Outcome | What the person sees. |

### Field

A typed field: a record field, an input, a param.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `type` | yes | string | A type expression (03). |

### Fielded

A domain or port error, or a domain or port event: an element with optional fields.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `fields` |  | list of Field | Its fields. |

### Frozen

What a freeze wrote (FS-IR-71).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `hash` | yes | string | The content hash. |
| `act` | yes | string | The act's record ID. |
| `at` | yes | string | When. |

### GroupNode

A `group` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `children` | yes | list of Node | Its nodes. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `enabledWhen` |  | string | Usable only while this holds. |
| `accessibility` |  | Accessibility | What assistive technology says. |

### Handling

What the person can do about an error.

- `correct`: Correct the input.
- `retry`: Try the same action again.
- `acknowledge`: Only acknowledge.

### Hook

A neutral hook (FS-IR-54).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `at` | yes | HookAt | Where it attaches. |
| `purpose` | yes | HookPurpose | What it is for. |
| `reason` | yes | string | Why the IR cannot say it. |

### HookAt

Where a hook attaches.

- `node`: A node of a screen.
- `moment`: A moment of a screen.

### HookPurpose

What a hook is for.

One of `visual`, `animation`, `accessibility`, `performance`.

### Icon

The app's icon: `png` asset IDs.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `flat` | yes | string | The full icon. |
| `foreground` |  | string | The foreground layer. |
| `monochrome` |  | string | The one-colour form. |

### Ignored

Pairs of states and events deliberately not handled.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `states` | yes | list of string | The states. |
| `events` | yes | list of string | The events. |
| `rationale` | yes | string | Why they are not handled. |

### Implementation

A target's module.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `module` | yes | string | A path under `native/<target>/`. |

### InputError

An error shown at an input.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `when` | yes | string | When it shows. |
| `text` | yes | string | Its text key. |

### InputNode

An `input` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `text` | yes | string | The label's text key. |
| `value` | yes | string | The `string` shown. |
| `lines` | yes | Lines | One line or several. |
| `send` | yes | Send | The event a change sends; its one param is `value`. |
| `error` |  | InputError | An error shown at the input. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `enabledWhen` |  | string | Usable only while this holds. |
| `accessibility` |  | Accessibility | What assistive technology says. |

### Items

What a list node lists.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `in` | yes | string | A list expression. |
| `as` | yes | string | The item's variable. |
| `key` | yes | string | An expression over the item that identifies it. |

### Kind

The four kinds of IR file.

- `domain`: Shared business concepts.
- `port`: A capability from the platform.
- `feature`: A vertical piece of the app.
- `composition`: The app shell.

### LadderEntry

A ladder entry (FS-IR-77).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `element` |  | string | The element; absent for a port itself. |
| `rung` | yes | Rung | The rung taken. |
| `origin` | yes | list of Origin | Why. |
| `rejected` | yes | list of Rejected | Why each lower rung was not enough. |

### Launch

The launch screen.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `background` | yes | string | The path of a colour token. |
| `mark` |  | string | A `png` asset. |

### LetStep

A `let` step.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `name` | yes | string | The name bound. |
| `type` | yes | string | Its type. |
| `value` | yes | string | Its value. |

### Lifecycle

A lifecycle: a machine over one enum field of its subject (FS-IR-27).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `subject` | yes | Subject | The type and its enum field the machine runs on. |
| `initial` | yes | string | The state it starts in. |
| `states` | yes | list of State | Its states. |
| `events` |  | list of Event | Its events. |
| `transitions` | yes | list of Transition | Its transitions. |
| `ignored` |  | list of Ignored | Pairs not handled, on purpose. |

### Lines

One line or several.

- `single`: One line.
- `multiple`: Several lines.

### Link

A link from a feature's exit to a feature's entry.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `from` | yes | string | `alias.Exit`. |
| `to` | yes | string | `alias.Entry`. |
| `with` |  | map of string | The entry's params, over the exit's params. |

### ListNode

A `list` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `items` | yes | Items | What it lists. |
| `children` | yes | list of Node | The nodes of each item. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `enabledWhen` |  | string | Usable only while this holds. |
| `accessibility` |  | Accessibility | What assistive technology says. |

### Machine

A machine with its own events: a lifecycle's or a screen's.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `initial` | yes | string | The state it starts in. |
| `states` | yes | list of State | Its states. |
| `events` |  | list of Event | Its events. |
| `transitions` | yes | list of Transition | Its transitions. |
| `ignored` |  | list of Ignored | Pairs not handled, on purpose. |

### MessageNode

A `message` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `text` | yes | string | Its text key. |
| `args` |  | map of string | Its placeholders. |
| `severity` | yes | Severity | How serious it is. |
| `children` |  | list of Node | Nodes inside it. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `enabledWhen` |  | string | Usable only while this holds. |
| `accessibility` |  | Accessibility | What assistive technology says. |

### Meta

The keys every element has, in canonical order (FS-IR-11).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |

### Moment

A moment.

One of `appear`, `disappear`, `foreground`, `background`.

### MomentRef

A moment of a screen.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `screen` | yes | string | The screen. |
| `on` | yes | Moment | The moment. |

### Navigation

Entries, routes and exits (FS-IR-47).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `entries` | yes | list of Entry | Where the feature can be entered. |
| `routes` |  | list of Route | Moves between its screens. |
| `exits` |  | list of Exit | Where it hands over. |

### Node

A view node.

- `text`: Text to read.
- `input`: Text to enter.
- `action`: Something to do.
- `list`: One node per item of a list.
- `group`: Nodes that belong together.
- `progress`: Work in progress.
- `message`: A message.

### NodeRef

A node of a screen.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `screen` | yes | string | The screen. |
| `node` | yes | string | The node. |

### NonFunctional

A non-functional requirement (FS-IR-53).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `criterion` | yes | Criterion | How it is measured. |

### Operation

An operation (FS-IR-31).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `input` | yes | list of Field | Its inputs. |
| `output` | yes | string | A type expression; `unit` for none. |
| `raises` | yes | list of Raise | The errors it raises and what each leaves. |
| `preconditions` |  | list of Condition | Promises of the caller. |
| `postconditions` |  | list of Condition | Promises of the operation. |
| `timing` | yes | Timing | How long it may take. |
| `threading` | yes | Threading | Which thread calls and completes. |
| `default` |  | PortDefault | The answer of an optional port without a module. |

### Operator

A comparison.

One of `<`, `<=`, `==`, `>=`, `>`.

### Origin

One item of an origin (FS-IR-13): an externally tagged reference.

- `brief`: A statement of the brief: a requirement (`R-n`), goal (`G-n`), exclusion (`X-n`), non-functional entry (`N-n`) or architecture entry (`A-n`) (SP-C, Q-WRITE-1).
- `decision`: A decision record.
- `rule`: A team rule.
- `citation`: A citation of this file.
- `assumption`: An assumption of this file.
- `inference`: Elements it is derived from.

### Outcome

What the person sees of an error.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `surface` | yes | Surface | Where it shows. |
| `message` | yes | string | A text key. |

### Owner

Who owns a port's modules (FS-IR-30).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `party` | yes | Party | The kind of owner. |
| `name` | yes | string | The person, team or vendor. |

### Party

The kind of owner.

- `us`: People of this project.
- `third-party`: A vendor's SDK or service.
- `platform`: The operating system's own service.

### Pin

A pin (FS-IR-66).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `version` | yes | Version | The provider's version. |
| `interface` | yes | string | The hash of the interfaces used. |

### PortAnswer

A port's answer in a scenario.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `operation` | yes | string | `alias.operation`. |
| `expect` |  | list of string | What the call's inputs must satisfy. |
| `answer` | yes | Answer | The answer. |

### PortDefault

The default answer of an optional port's operation (FS-IR-35).

- `returns`: A constant of the output type.
- `fails`: An error the operation raises.

### ProfileUse

A profile used.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The profile's ID. |
| `version` | yes | Range | The versions accepted. |

### ProgressNode

A `progress` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `accessibility` | yes | Accessibility | What assistive technology says (a label is required). |

### Protocol

A port's protocol: a machine whose events are the port's operations and pushed events (FS-IR-36).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `initial` | yes | string | The state it starts in. |
| `states` | yes | list of State | Its states. |
| `transitions` | yes | list of Transition | Its transitions. |
| `ignored` |  | list of Ignored | Pairs not handled, on purpose. |

### Raise

An error an operation raises, with what a call ending with it leaves (FS-IR-32).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `error` | yes | string | An error of the port. |
| `effect` | yes | FailureEffect | What it leaves behind. |

### Range

A string.

### Record

A value type.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `fields` | yes | list of Field | Its fields. |
| `invariants` |  | list of Condition | What every value keeps. |

### Rejected

A lower rung and why it was not enough.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `rung` | yes | Rung | The rung. |
| `reason` | yes | string | Why not. |

### Requirement

A requirement on another file (FS-IR-61).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `ir` | yes | string | The provider's IR ID. |
| `as` | yes | string | The alias references use. |
| `version` | yes | Range | The versions accepted. |
| `pinned` |  | Pin | The version and interface checked against, written by the engine. |

### ReturnStep

A `return` step.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `value` |  | string | The result; absent for `unit`. |

### Risk

How risky a file is.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `level` | yes | RiskLevel | The level. |
| `reasons` | yes | list of string | Why. |

### RiskLevel

A risk level.

One of `low`, `medium`, `high`.

### Role

The kind of an action.

- `primary`: The main action.
- `secondary`: Another action.
- `destructive`: An action that removes or loses something.
- `navigation`: An action that moves somewhere.

### Route

A route.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `from` | yes | string | The screen it starts at. |
| `to` | yes | string | The screen it leads to. |
| `kind` | yes | RouteKind | How it moves. |
| `params` |  | map of string | The target's params (push and modal). |
| `onArrive` |  | Send | The event sent to the screen shown again (back). |

### RouteKind

How a route moves.

- `push`: The target goes on top; the person can go back.
- `modal`: The target is presented over the current screen until a back closes it.
- `back`: The top screen closes.

### RunEffect

A `run` effect.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `useCase` | yes | string | A use case of the feature. |
| `with` |  | map of string | Its inputs. |
| `onSuccess` |  | string | The event its result is sent as. |
| `onFailure` |  | string | The event its error is sent as. |

### Rung

A rung.

One of `L0`, `L1`, `L2`, `L3`, `L4`.

### Scenario

A scenario (FS-IR-50).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `covers` | yes | list of string | Use cases and feature errors it exercises. |
| `start` | yes | Start | Where it starts. |
| `ports` |  | list of PortAnswer | Port answers, in the order calls happen. |
| `steps` | yes | list of ScenarioStep | What the person does and what is seen. |

### ScenarioStep

A scenario step.

- `send`: The person sends an event.
- `expect`: What must be seen.
- `back`: The person's system back, in a journey only (FS-IR-86).

### Scope

How long a port instance lives.

- `app`: For the life of the app, shared.
- `feature`: One per entry into each consumer.

### Screen

A screen (FS-IR-44).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `params` |  | list of Field | What it is opened with. |
| `fields` |  | list of ScreenField | Its state, assigned by transitions. |
| `derived` |  | list of Derived | Values computed from the rest. |
| `machine` | yes | Machine | Its machine. |
| `view` | yes | View | Its view. |

### ScreenField

A screen field.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `type` | yes | string | Its type. |
| `initial` | yes | string | Its value when the screen opens. |

### ScreenStart

A start at a screen.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The screen. |
| `with` |  | map of string | Its params. |

### Send

A send of an event with its arguments: a view node's or a scenario step's.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `event` | yes | string | The event. |
| `with` |  | map of string | Its params. |

### Severity

How serious a message is.

- `info`: Information.
- `error`: An error.

### Start

Where a scenario starts.

- `entry`: At an entry.
- `screen`: At a screen opened with params.

### State

A state.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `terminal` |  | boolean | No transition leaves it. |
| `entry` |  | list of Effect | Effects asked for on entering it (screens only). |

### Status

Draft or frozen.

- `draft`: Changed only by recorded operations.
- `frozen`: Never changes.

### Step

A step (FS-IR-41).

- `check`: Ends with an error unless a condition holds or a value keeps its type's invariants.
- `let`: Binds a name.
- `call`: Calls a port operation.
- `apply`: Sends an event to a lifecycle.
- `return`: Ends with a result.

### Strings

Text keys and their catalog (FS-IR-49).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `language` | yes | string | The BCP 47 tag of the source language. |
| `catalog` | yes | string | The ID of a `strings` asset. |
| `keys` | yes | list of TextKey | The keys. |

### Subject

A lifecycle's subject.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `type` | yes | string | A type of the file. |
| `field` | yes | string | One of its enum fields. |

### Surface

Where an error shows.

- `field`: Beside the field.
- `notice`: A notice the person can dismiss.
- `blocking`: A message that blocks the screen.

### TextKey

A text key: no title, its words are in the catalog.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The key. |
| `description` | yes | string | What the text is for. |
| `args` |  | list of string | Its placeholders. |
| `origin` |  | list of Origin | Where it comes from. |

### TextNode

A `text` node.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `text` |  | string | A text key. |
| `args` |  | map of string | Its placeholders. |
| `value` |  | string | A computed `string` instead of a key. |
| `visibleWhen` |  | string | Shown only while this holds. |
| `enabledWhen` |  | string | Usable only while this holds. |
| `accessibility` |  | Accessibility | What assistive technology says. |

### Threading

Threads of a call.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `call` | yes | CallThread | Where it may be called. |
| `completion` | yes | CompletionThread | Where it completes. |

### Timing

Timing of an operation (FS-IR-33).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `mode` | yes | TimingMode | Whether the caller waits. |
| `timeoutMs` | yes | integer | How long the port waits before giving up. |
| `onTimeout` | yes | string | The error a timeout ends with. |

### TimingMode

Whether the caller waits.

- `suspending`: The call suspends until an answer.
- `immediate`: The call answers at once.

### Transition

A transition.

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `from` | yes | list of string | The states it leaves from. |
| `event` | yes | string | The event that fires it. |
| `to` | yes | string | The state it enters. |
| `guard` |  | string | A `bool` expression; the last transition of a group has none. |
| `assign` |  | map of string | New values of screen fields (screens only). |
| `effects` |  | list of Effect | Effects asked for (screens only). |

### TypeDef

A type: entity, value or enum (FS-IR-26).

- `entity`: A record with an identity.
- `value`: A record compared by its fields only.
- `enum`: A closed set of values.

### UseCase

A use case (FS-IR-40).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `input` | yes | list of Field | Its inputs. |
| `output` | yes | string | A type expression; `unit` for none. |
| `errors` | yes | list of string | Feature errors it can end with. |
| `preconditions` |  | list of Condition | Promises of the caller. |
| `postconditions` |  | list of Condition | Promises of the use case. |
| `steps` | yes | list of Step | Its steps, in order. |

### Variance

A declared difference between targets (FS-IR-82).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `element` | yes | string | The element that differs. |
| `targets` | yes | map of string | What differs, per target. |
| `reason` | yes | string | Why. |

### Version

A string.

### View

A screen's view (FS-IR-46).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `title` | yes | string | A text key. |
| `nodes` | yes | list of Node | Its nodes, in reading order. |

### Wiring

A wiring of a port (FS-IR-59).

| Key | Required | Type | Meaning |
|---|---|---|---|
| `id` | yes | string | The element's ID, unique in its collection. |
| `title` | yes | string | One line a person reads. |
| `description` | yes | string | One line, at most 240 characters. |
| `rationale` |  | string | Why the element is so. |
| `origin` |  | list of Origin | Where it comes from; nested elements inherit their container's. |
| `annotations` |  | Annotations | L1 profile annotations, L2 asset bindings and L3 marks. |
| `port` | yes | string | The alias of a required port file. |
| `consumers` | yes | list of string | The features that get it. |
| `scope` | yes | Scope | How long one instance lives. |
