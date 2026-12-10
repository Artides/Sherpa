import Foundation
import NotesDomain
import NotesNoteStore

/// Keeps the notes in one JSON file on the device, most recently stored first.
public actor JSONFileNoteStore: NoteStore {
  private let file: URL

  /// - Parameter directory: where the file lives; the app's Application Support folder when nil.
  public init(directory: URL? = nil) {
    let base = directory ?? URL.applicationSupportDirectory
    file = base.appending(path: "notes.json")
  }

  public func list() async throws(NoteStoreError) -> [Note] {
    try read()
  }

  public func save(note: Note) async throws(NoteStoreError) -> Note {
    var notes = try read()
    var stored = note
    if stored.id.isEmpty { stored.id = UUID().uuidString }
    notes.removeAll { $0.id == stored.id }
    notes.insert(stored, at: 0)
    try write(notes)
    return stored
  }

  private func read() throws(NoteStoreError) -> [Note] {
    guard FileManager.default.fileExists(atPath: file.path) else { return [] }
    do {
      return try JSONDecoder().decode([Note].self, from: Data(contentsOf: file))
    } catch {
      throw NoteStoreError.unavailable
    }
  }

  private func write(_ notes: [Note]) throws(NoteStoreError) {
    do {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try JSONEncoder().encode(notes).write(to: file, options: .atomic)
    } catch {
      throw NoteStoreError.unavailable
    }
  }
}
