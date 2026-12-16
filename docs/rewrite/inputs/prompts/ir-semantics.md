## How an IR is read

These rules are part of every IR file. The reference interpreter of sherpa applies them, and the test vectors are what it computes. A question these rules answer is not a gap.

**Preconditions.** A precondition of a port's operation or of a use case is a promise of the caller. A call that breaks it is a fault of the caller, and the operation promises nothing for it: no error, no result, no effect is specified, and none is to be asked for. What the operation promises holds only for calls that meet its preconditions.

**Types, invariants and machines.** An invariant of a type is checked in one place only: a use-case step `check` with `value` and `type`. Building a value, an assignment, the answer of a port and a machine's `apply` do not check invariants: a use case that needs a valid value checks it before it uses it, and a domain file does not say when its invariants are checked, because its use cases do. `apply` sends an event to the state machine of a value: it sets the state field to the target of the transition and changes nothing else; when no transition leaves the current state on that event (a final state has none), the step ends with its `else` error. `==` compares two values field by field. `identity` names the field a store uses to find an entity again; it does not change `==`. Whether a value in a given state may be edited is said by the use case that edits it (a precondition, a check or a guard), not by the domain.

**Expressions.** Guards, assignments, derived values, invariants and conditions are CEL. `size(text)` counts Unicode code points. `text.matches(re)` is true when the regular expression matches anywhere in the text; `\s` is a character with the Unicode White_Space property (tab, line feed, U+000B, U+0085, a no-break space U+00A0, U+2028 and an ideographic space U+3000 are white space; a zero-width space U+200B and U+FEFF are not), and `\S` is everything else; a pattern is read one code point at a time. An `int` is a 64-bit signed integer. An enum value is its ID as a string.

**State machine of a screen (`viewState`).**
- Opening a screen: fields take their `initial` values, computed from the screen's parameters; the machine enters `initial`; the `entry` effects of that state run.
- An event in a terminal state does nothing.
- Otherwise the candidates are the transitions for that event from the current state, in the order they are written. The first whose guard is absent or true is taken; the others are not looked at. Write the guarded transition before the unguarded one.
- No candidate at all: the pair must be listed under `ignored`, and then nothing happens. Candidates whose guards are all false: nothing happens.
- A transition taken: every right-hand side of `assign` and every argument of its effects is computed from the values before the transition (state, parameters, fields, derived values, event parameters). Then the fields are assigned, the state becomes `to`, and the effects run in order: first those of the transition, then, only if the state changed, the `entry` effects of the new state.
- Derived values are recomputed from parameters and fields whenever they are read. They are never assigned.
- `run` runs a use case to its end, then sends `onSuccess` with `result`, or `onFailure` with `error` (the ID of the feature error, as a string), to the same screen. This happens inside the handling of the first event: an event is handled to its end, including the events it causes, before anything else.
- `navigate` with a `push` route opens the target screen on top with the route's `params`. With a `back` route it closes the top screen; then, if the route has `onArrive`, that event is sent to the screen now on top. When no screen is below, the stack is left empty and nothing else happens: the feature has ended, and what is shown next is the host's business. Nothing else moves the stack: a system back gesture is not a route.

**Use case.** Steps run in order, with the inputs and earlier bindings in scope.
- `let` binds a value. `check` with `expr` ends the use case with the error `else` when the expression is false; `check` with `value` and `type` does so when the value breaks an invariant of the type.
- `apply` sends an event to a domain state machine for the value `to` (a value, not a state). It binds the changed value under `as`. When the machine has no transition for the event in the value's state, or the state is terminal, the use case ends with the error `else`.
- `call` calls a port operation. A port error ends the use case with the feature error that `errors` maps it to. Nothing is retried. A timeout is the port's business: the caller sees the port's error and knows nothing else.
- `return` ends the use case with a value. Preconditions are promises of the caller and are not checked at run time; postconditions are promises of the use case.

**Domain state machine.** Same choice of transition as above. It changes only the field named by `subject.field`.

**View.** A node without `visibleWhen` is visible. A node under a list is visible when its condition holds for at least one item. A child of an invisible node is invisible. A node is enabled when it is visible and its `enabledWhen` is absent or true. Texts are keys of the string catalog; the catalog file holds the words. An `input` shows its `value` and sends its `send` event on every change, with the whole new text as the parameter `value`. In an input with `lines: single`, every line break in the text (a pasted one included: CR, LF, CR LF, U+2028, U+2029) becomes one space before the event is sent; with `lines: multiple` the text is sent as it is. Layout, spacing, colors and components are the pack's and the implementer's, inside the `discretion` the file declares.

**Ports.** A scenario's `ports` are the answers of the ports in the order the calls are made, across all operations. A port operation's description, preconditions and postconditions are all that is promised; what a module people own does beyond them is not part of the specification.

**Other files.** A file is read together with the files it `requires`. Those are frozen: they passed their own gate. `handling`, `nonFunctional` and `annotations` do not change what the state machines do. A `nonFunctional` criterion is measured by people and tools outside this pass: an implementer writes no code to measure it, and how it is measured is not a gap.

**Compositions.** A wiring gives a feature the port it requires. In the app, the port is the module the port file names for the target under `implementations`; the generated fake of a port is for tests and nothing else. `scope: app` means one instance serves every use for as long as the app runs. The generated code takes that instance as an argument: who makes it, and when, is the business of the host that people own, and is not a gap. A composition has no screens and no state of its own: what the user sees is what the features it composes say.
