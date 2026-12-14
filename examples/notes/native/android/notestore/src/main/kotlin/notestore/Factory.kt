// Written by people: how the generated app makes the store (M16, 0144). sherpa never writes here.
package notestore

import generated.notes.notestore.NoteStore
import generated.notes.notestore.NoteStoreEnvironment

/** The one way the generated app makes this module: the environment the app gives, the port it gets. */
public fun makeNoteStore(environment: NoteStoreEnvironment): NoteStore = JsonFileNoteStore(environment.files)
