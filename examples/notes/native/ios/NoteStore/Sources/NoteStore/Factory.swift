// Written by people: how the generated app makes the store (M16, 0144). sherpa never writes here.
import Foundation
import NotesNoteStore

/// The one way the generated app makes this module: the environment the app gives, the port it gets.
public func makeNoteStore(environment: NoteStoreEnvironment) -> any NoteStore {
  JSONFileNoteStore(directory: environment.files)
}
