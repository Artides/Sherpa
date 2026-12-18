import Foundation
import AppRuntime
import LendDomain
import LendLoanStore

/// The store of lend.loan-store for the app: the loans and the friends in one JSON file in the
/// app's Application Support folder, written whole on every save. Reading the loans moves each
/// lent loan whose due date has passed to due, as the life of a loan says. Under tests each store
/// is a new one in memory.
public func makeLendLoanStore(environment: AppEnvironment) -> any LendLoanStorePort {
  if environment.testing {
    return DeviceLoanStore(shelf: Shelf(file: nil))
  }
  return DeviceLoanStore(shelf: Shelf.device)
}

/// What the store keeps.
struct Contents: Codable, Sendable {
  var loans: [LendDomain.Loan] = []
  var friends: [LendDomain.Friend] = []
}

/// The store's contents, read once and written whole; one writer at a time.
actor Shelf {
  /// The shelf of the app, over its file.
  static let device = Shelf(file: Shelf.deviceFile())

  private let file: URL?
  private var contents: Contents?

  init(file: URL?) {
    self.file = file
  }

  private static func deviceFile() -> URL? {
    guard let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else {
      return nil
    }
    return base.appendingPathComponent("Lend", isDirectory: true).appendingPathComponent("store.json")
  }

  private func read() throws -> Contents {
    if let contents { return contents }
    var loaded = Contents()
    if let file, FileManager.default.fileExists(atPath: file.path) {
      loaded = try Wire.decoder().decode(Contents.self, from: Data(contentsOf: file))
    }
    contents = loaded
    return loaded
  }

  private func write(_ next: Contents) throws {
    if let file {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try Wire.encoder().encode(next).write(to: file, options: [.atomic, .completeFileProtection])
    }
    contents = next
  }

  func loans(now: Date) throws -> [LendDomain.Loan] {
    var current = try read()
    var changed = false
    for index in current.loans.indices {
      let loan = current.loans[index]
      if loan.status == .lent, loan.dueOn <= now, let due = LoanLifecycle.apply(.reachDue, to: loan) {
        current.loans[index] = due
        changed = true
      }
    }
    if changed { try write(current) }
    // Due ones first, then by due date, then by the thing's name.
    return current.loans.sorted { a, b in
      if (a.status == .due) != (b.status == .due) { return a.status == .due }
      if a.dueOn != b.dueOn { return a.dueOn < b.dueOn }
      return a.thing.localizedCaseInsensitiveCompare(b.thing) == .orderedAscending
    }
  }

  func save(loan: LendDomain.Loan) throws -> LendDomain.Loan {
    var current = try read()
    var stored = loan
    if stored.id.isEmpty { stored.id = UUID().uuidString }
    if let index = current.loans.firstIndex(where: { $0.id == stored.id }) {
      current.loans[index] = stored
    } else {
      current.loans.append(stored)
    }
    try write(current)
    return stored
  }

  func friends() throws -> [LendDomain.Friend] {
    try read().friends.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
  }

  func save(friend: LendDomain.Friend) throws -> LendDomain.Friend {
    var current = try read()
    var stored = friend
    if stored.id.isEmpty { stored.id = UUID().uuidString }
    if let index = current.friends.firstIndex(where: { $0.id == stored.id }) {
      current.friends[index] = stored
    } else {
      current.friends.append(stored)
    }
    try write(current)
    return stored
  }
}

/// The port over a shelf: any failure to read or write is Unavailable, and nothing changed.
struct DeviceLoanStore: LendLoanStorePort {
  let shelf: Shelf

  func listLoans() async throws(LendLoanStoreError) -> [LendDomain.Loan] {
    do {
      return try await shelf.loans(now: Date())
    } catch {
      throw LendLoanStoreError.unavailable
    }
  }

  func saveLoan(loan: LendDomain.Loan) async throws(LendLoanStoreError) -> LendDomain.Loan {
    do {
      return try await shelf.save(loan: loan)
    } catch {
      throw LendLoanStoreError.unavailable
    }
  }

  func listFriends() async throws(LendLoanStoreError) -> [LendDomain.Friend] {
    do {
      return try await shelf.friends()
    } catch {
      throw LendLoanStoreError.unavailable
    }
  }

  func saveFriend(friend: LendDomain.Friend) async throws(LendLoanStoreError) -> LendDomain.Friend {
    do {
      return try await shelf.save(friend: friend)
    } catch {
      throw LendLoanStoreError.unavailable
    }
  }
}
