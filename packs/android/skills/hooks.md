# Neutral hooks in a Compose screen

The slice lists the neutral hooks attached to this screen under `hooks`. Each is a place where one platform may refine how something looks or moves; none changes what the IR observes. The generated `Hooks.kt` of the module declares them as `<Module>Hooks.<hook>`, each with an empty default.

- A hook on a node (`at.node`): call it once the node is composed, with `LaunchedEffect(Unit) { <Module>Hooks.<hook>(<Module>HookContext("<hook>", "<screen>", "<node>", null)) }` inside the node's composable, beside its `testTag`.
- A hook on a moment (`at.on`): `appear` and `disappear` go in a `DisposableEffect(Unit)` of the screen (`appear` in its body, `disappear` in `onDispose`); `foreground` and `background` observe `LocalLifecycleOwner.current.lifecycle` and call the hook on `ON_START` and `ON_STOP`. The context's `node` is null and its `moment` is the IR's word.
- Give a hook only its context. Never the view model, a state, or a lambda that sends an event: a hook must not be able to change what the screen shows or does.
- Mark each call with `// sherpa:<hook>` on the line before it.
