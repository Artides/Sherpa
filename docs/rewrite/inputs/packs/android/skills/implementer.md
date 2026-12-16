# Writing Kotlin for the Jetpack Compose pack

You write one file at a time. The stub you get is the contract: keep every `public` declaration exactly as it is
(name, parameters, types) and add no other `public` declaration. Everything you add is `private`. Replace every
`TODO("sherpa: not generated")`. Keep the `package` line and the imports of the stub; add an import only for what the
architecture rules of your unit allow.

The project compiles in explicit API mode: a declaration without `public`, `private` or `internal` does not compile,
except an `override`.

## What is already there

- Domain types are `data class`es and `enum class`es in the package of their IR. An enum entry is the IR value with a
  capital first letter (`draft` → `NoteStatus.Draft`) and has the IR value as `.id`.
- A port is an `interface` with `suspend` operations that return `<Port>Result<T>`: `<Port>Result.Ok(value)` or
  `<Port>Result.Failed(error)`, where `error` is an entry of `<Port>Error`. Nothing throws.
- A use case returns `<Feature>Result<T>`: `Success(value)` or `Failure(error)` with an entry of `<Feature>Error`.
- `Contracts.kt` of the feature has, per screen: `<Screen>Phase`, `<Screen>Event` (a sealed interface; an event without
  parameters is a `data object`), `<Screen>Node`, `<Screen>State` and `<Screen>Modeling`; and the routes as `<Feature>Route`.
- Texts are Android string resources named by the string key of the IR: `R.string.<key>`; `R` is in the package of the
  feature, so it needs no import. Arguments are positional, in the order the IR lists them.
- Motion tokens are in `MotionTokens`.

## Units

**Invariants.** `brokenInvariant()` checks the invariants in the order of the IR and returns the ID of the first that
is false. Translate each CEL expression literally. `size(x)` of a string counts Unicode code points:
`x.codePointCount(0, x.length)`.

**State machine.** `apply` returns `subject.copy(<field> = <target state>)` for the transition the IR has for the
event in the subject's state, and `null` when there is none.

**Use case.** Follow the steps of the IR in order. A port call that fails maps to the feature error the step names; no
exception is thrown or caught. Construct domain values with their constructors.

**State holder.** The class extends `ViewModel` and holds one `MutableStateFlow<<Screen>State>`; `state` is its
read-only view. Do not use `viewModelScope`, `LiveData` or Compose state: `start` and `send` are `suspend` and do all
their work, to the end, in the coroutine of the caller. That is what makes a scenario replayable.

- Build every `<Screen>State` through one private function that takes the phase and the fields and computes the
  derived values and the `visible` and `enabled` sets from them, exactly as the IR's `visibleWhen` and `enabledWhen`
  say. A node without `visibleWhen` is always visible; a node inside a list is visible when the list is.
  A node is in `enabled` only when it is visible and its `enabledWhen` holds (no `enabledWhen` means enabled).
- The initial value of the flow is the initial state of the IR with the initial values of the fields; parameters of
  the screen are constructor parameters.
- `start` runs what the initial state runs on entry. `send` finds the transition of the current phase for the event,
  checks its guard, applies its assignments, enters the target state, runs the use case the state invokes on entry and
  sends itself the result event the IR names (`onSuccess`, `onFailure`), then asks for the route with `navigate`.
  An event without a transition in the current phase changes nothing.
- Create the use cases in the constructor from the ports.

**View.** A `@Composable` function that takes the state holder. Collect the state with
`collectAsStateWithLifecycle()`. Render the nodes of the IR in document order with Material 3 components.

- Every node carries `Modifier.testTag(<Screen>Node.<Node>.id)`.
- Show a node only when `state.visible` contains it; enable a control only when `state.enabled` contains it. Write no
  other condition on phase or fields for that.
- A node with `error: {when, text}` shows the error under itself while `when` holds: write `when` as a condition on the
  state's fields (`state.failure == "ValidationFailed"`), the only condition on fields a view writes. On a text field it
  is `isError = <when>` and `supportingText = { if (<when>) Text(stringResource(R.string.<text>)) }`; on any other node,
  a `Text` in the error color right after it.
- Every text comes from `stringResource(R.string.<key>, args…)`; a node with `accessibility.label` sets
  `Modifier.semantics { contentDescription = … }` from the string resource of that key.
- The content of a screen scrolls: put it in a `Column` with `Modifier.verticalScroll(rememberScrollState())` and
  `Modifier.imePadding()`, or in a `LazyColumn` when the screen is one list, so that every control can be reached on a
  small screen and with the keyboard open. A list inside a scrolling column is a plain `Column` of its rows.
- To send an event, launch on a `rememberCoroutineScope()`: `scope.launch { model.send(<Screen>Event.<Event>) }`.
- A node with `accessibility.announce` is a live region: `Modifier.semantics { liveRegion = LiveRegionMode.Polite }`.
- An action's `role` picks the component: `primary` a `Button`, `secondary` an `OutlinedButton`, `navigation` a
  `TextButton`, `destructive` an `OutlinedButton` in the error color. Declare no type for it, or for anything else:
  a helper is a private function.
- The comment `// sherpa:<id>` goes on its own line directly above the code it marks.
- The view keeps no state of the feature. A text field shows the value in the state and sends the IR's event on change. For an input with `lines: single`, use `singleLine = true` and send the text with every line break (CR, LF, CR LF, U+2028, U+2029) turned into one space, a pasted one included: `value.replace("\r\n", " ").replace(Regex("[\r\n\u2028\u2029]"), " ")`. A multi-line input sends the text as it is.
