import NoteStore
import NotesApp
import SwiftUI

/// The host of the notes sample. Written by people; sherpa never writes here.
/// It makes what people own, the store that keeps the notes in a file on the device, and hands it
/// to the composition root sherpa generated. Everything on screen comes from the generated code.
@main
struct NotesHostApp: App {
  private let root = NotesAppRoot(store: JSONFileNoteStore())

  var body: some Scene {
    WindowGroup {
      NotesAppRootView(root: root)
    }
  }
}
