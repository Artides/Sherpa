import Foundation
import NotesDomain
import NotesNoteStore
import os

/// Keeps the notes in one JSON file on the device, most recently stored first.
///
/// Every operation runs on one serial queue, in the order it was called, and reads the file only once: after the first read
/// the notes are kept in memory. An operation that takes longer than the contract's 5 seconds ends with `unavailable`; it may
/// still complete on the queue, and the operations after it wait their turn. The file is written with complete file
/// protection and stays in the device's backups. A file that cannot be decoded is moved aside, kept for whoever looks, and
/// logged; the store starts again from an empty list instead of failing for ever. Only a missing file is an empty store:
/// any other error reading it is `unavailable`.
public actor JSONFileNoteStore: NoteStore {
  private static let timeout: TimeInterval = 5
  private static let log = Logger(subsystem: "notestore", category: "JSONFileNoteStore")

  private let file: URL
  private let queue = DispatchQueue(label: "notestore.file")
  /// The notes as last read or written; touched only on `queue`.
  private let cache = Cache()

  /// - Parameter directory: where the file lives; the app's Application Support folder when nil.
  public init(directory: URL? = nil) {
    let base = directory ?? URL.applicationSupportDirectory
    file = base.appending(path: "notes.json")
  }

  public func list() async throws(NoteStoreError) -> [Note] {
    try await run { [file, cache] in try Self.load(file, cache) }
  }

  public func save(note: Note) async throws(NoteStoreError) -> Note {
    try await run { [file, cache] in
      var notes = try Self.load(file, cache)
      var stored = note
      if stored.id.isEmpty { stored.id = UUID().uuidString }
      notes.removeAll { $0.id == stored.id }
      notes.insert(stored, at: 0)
      try Self.store(notes, file)
      cache.notes = notes
      return stored
    }
  }

  /// Runs `work` on the queue and waits for it at most `timeout` seconds. Every error is logged and becomes `unavailable`.
  private func run<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws(NoteStoreError) -> T {
    let result: Result<T, NoteStoreError> = await withCheckedContinuation { continuation in
      let once = Once(continuation)
      queue.async {
        do {
          once.resume(.success(try work()))
        } catch {
          Self.log.error("the note store failed: \(String(describing: error), privacy: .public)")
          once.resume(.failure(.unavailable))
        }
      }
      DispatchQueue.global().asyncAfter(deadline: .now() + Self.timeout) {
        if once.resume(.failure(.unavailable)) {
          Self.log.error("a note store operation took longer than \(Self.timeout) seconds")
        }
      }
    }
    switch result {
    case .success(let value): return value
    case .failure(let error): throw error
    }
  }

  private static func load(_ file: URL, _ cache: Cache) throws -> [Note] {
    if let notes = cache.notes { return notes }
    let data: Data
    do {
      data = try Data(contentsOf: file)
    } catch where isMissing(error) {
      cache.notes = []
      return []
    }
    do {
      let notes = try JSONDecoder().decode([Note].self, from: data)
      cache.notes = notes
      return notes
    } catch {
      let aside = file.deletingLastPathComponent().appending(path: "\(file.lastPathComponent).unreadable-\(Int(Date().timeIntervalSince1970))")
      try FileManager.default.moveItem(at: file, to: aside)
      log.error("notes.json could not be decoded and was moved to \(aside.lastPathComponent, privacy: .public): \(String(describing: error), privacy: .public)")
      cache.notes = []
      return []
    }
  }

  private static func store(_ notes: [Note], _ file: URL) throws {
    try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    #if os(iOS)
      try JSONEncoder().encode(notes).write(to: file, options: [.atomic, .completeFileProtection])
    #else
      try JSONEncoder().encode(notes).write(to: file, options: .atomic)
    #endif
  }

  /// Only "there is no such file": a file that exists but cannot be read, or whose existence cannot be told, is an error.
  private static func isMissing(_ error: any Error) -> Bool {
    let error = error as NSError
    if error.domain == NSCocoaErrorDomain && error.code == NSFileReadNoSuchFileError { return true }
    if error.domain == NSPOSIXErrorDomain && error.code == Int(ENOENT) { return true }
    if let underlying = error.userInfo[NSUnderlyingErrorKey] as? NSError { return isMissing(underlying) }
    return false
  }
}

/// The notes in memory, confined to the store's queue.
private final class Cache: @unchecked Sendable {
  var notes: [Note]?
}

/// Resumes a continuation once, whoever comes first: the work or the timeout.
private final class Once<T: Sendable>: @unchecked Sendable {
  private let lock = NSLock()
  private var continuation: CheckedContinuation<T, Never>?

  init(_ continuation: CheckedContinuation<T, Never>) {
    self.continuation = continuation
  }

  /// True when this call resumed it.
  @discardableResult
  func resume(_ value: T) -> Bool {
    lock.lock()
    let waiting = continuation
    continuation = nil
    lock.unlock()
    waiting?.resume(returning: value)
    return waiting != nil
  }
}
