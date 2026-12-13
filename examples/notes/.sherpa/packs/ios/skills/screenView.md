# Writing a SwiftUI view for this pack

The view tests read the accessibility tree of the view, as assistive technology does (0105, 0109). Three rules keep that tree the one the IR says:

- A node that contains other nodes (a list, a section, a group) gets `.accessibilityElement(children: .contain)` right before its `.accessibilityIdentifier`, as in the list below. Without it the identifier goes to every child, and the children's own nodes are never seen.
- A list container exists while it is shown, also when it has no item. An empty `Section` has no element, so put the rows in a `VStack` that always takes room: `VStack(spacing: 8) { ForEach(model.notes, id: \.id) { note in … } }.frame(maxWidth: .infinity, minHeight: 1).accessibilityElement(children: .contain).accessibilityIdentifier(NoteListNode.noteRows.rawValue)`. Never make the container itself conditional on the items: only `model.isVisible(.node)` decides whether it is shown.
- Every text field, single-line or multi-line (`axis: .vertical`), has `.accessibilityLabel` with the string the IR reads it by (its `accessibility.label`, else its `text`): `TextField(Strings.titleLabel, text: …).accessibilityLabel(Strings.titleLabel)`. A field with text and no label is read by its text alone.
