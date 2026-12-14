# Writing Swift for this pack

Swift 6 language mode with strict concurrency, iOS 17.

- A use case is a `Sendable` struct whose `callAsFunction` is `throws(FeatureError)`: the compiler refuses any other error. A port operation is `throws(PortError)`, so inside `do { try await store.save(note: note) } catch { … }` the `error` is the port's error enum: `switch error` over its cases and throw the feature error the IR maps each to, as `throw .storageFailed`. Keep one port call per `do`.
- A value that breaks an invariant: `value.brokenInvariant() != nil`.
- A machine: `Machine.apply(.event, to: value)` gives the changed value, or nil when the event is ignored.
- A state holder is `@MainActor @Observable public final class`. Keep the stub's `public private(set) var` fields. Store the parameters, the ports and `navigate` in `private let`. Build its use cases from the ports where it runs them.
- In `send`, switch on `(phase, event)`. Compute every right-hand side into `let` constants before you assign any field. `await` each use case and then `await send(...)` the result event; `await navigate(route)`.
- A use case throws the feature's error enum and nothing else, so in `do { result = try await CreateNote(store: store)(title: title, body: body) } catch { … }` the `error` is that enum. Its ID as text is `error.rawValue`.
- `size(text)` is `text.unicodeScalars.count`. `text.matches("\\S")` is `text.range(of: #"\S"#, options: .regularExpression) != nil`.
- `isVisible` and `isEnabled` switch over every case of the node enum, with no `default`.
- A view reads the state holder and sends events: `Button(Strings.save) { Task { await model.send(.saveTapped) } }`. A text field binds with `Binding(get: { model.title }, set: { value in Task { await model.send(.titleChanged(value: value)) } })`. For an input with `lines: single`, send the text with every line break (CR, LF, CR LF, U+2028, U+2029) turned into one space, a pasted one included: `value.replacingOccurrences(of: "\r\n", with: " ").replacingOccurrences(of: "[\r\n\u{2028}\u{2029}]", with: " ", options: .regularExpression)`. A multi-line input sends the text as it is.
- Every node gets `.accessibilityIdentifier(NoteListNode.busy.rawValue)` with its own case; show it only `if model.isVisible(.busy)` and add `.disabled(!model.isEnabled(.save))` to a control.
- A node with `error: {when, text}` shows the error right after itself while `when` holds: write `when` as a condition on the model's fields (`if model.failure == "ValidationFailed" { Text(Strings.noteInvalid).foregroundStyle(.red) }`), the only condition on fields a view writes.
- Texts come from `Strings` only: `Text(Strings.noNotes)`, `Strings.noteRow(title: note.title)`. The screen's title is `.navigationTitle(Strings.listTitle)`.
- A node with `accessibility.label` gets `.accessibilityLabel(Strings.loading)` with the string of that key. A node with `accessibility.announce` posts its text when it appears: `.onAppear { AccessibilityNotification.Announcement(Strings.loadFailed).post() }`.
- A list row: `ForEach(model.notes, id: \.id) { note in … }`.
- The comment `// sherpa:<id>` goes on its own line directly above the code it marks.
