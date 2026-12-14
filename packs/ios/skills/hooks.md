# Neutral hooks in a SwiftUI view

The slice lists the neutral hooks attached to this screen under `hooks`. Each is a place where one platform may refine how something looks or moves; none changes what the IR observes. The generated `Hooks.swift` of the module declares them as `<Module>Hooks.<hook>`, each with an empty default.

- A hook on a node (`at.node`): call it from that node with `.sherpaHook(<Module>Hooks.<hook>, .init(hook: "<hook>", screen: "<screen>", node: "<node>", moment: nil))`, after the node's `accessibilityIdentifier`.
- A hook on a moment (`at.on`): `appear` and `disappear` go on the screen's root with `.onAppear` and `.onDisappear`; `foreground` and `background` read `@Environment(\.scenePhase)` and call the hook in `.onChange(of: scenePhase)` when the phase becomes `.active` or `.background`. The context's `node` is nil and its `moment` is the IR's word.
- Give a hook only its context. Never the model, a field, a binding or a closure that sends an event: a hook must not be able to change what the screen shows or does.
- Mark each call with `// sherpa:<hook>` on the line before it.
