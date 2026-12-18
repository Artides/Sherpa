// Generated lend.loans/useCase/loadFriends from lend.loans@0.1.0 key 6f1741d1df88 by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// Gives every saved friend, to lend to one of them.
public struct LoadFriends: Sendable {
  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
  }

  /// Runs the steps of loadFriends; it fails with LoadFailed.
  /// - readFriends (call): Reads every stored friend.
  /// - giveFriends (return): Gives the friends read.
  public func callAsFunction() async throws(LendLoansError) -> [LendDomain.Friend] {
    // readFriends
    let friends: [LendDomain.Friend]
    do throws(LendLoanStoreError) {
      friends = try await store.listFriends()
    } catch {
      throw LendLoansError.loadFailed
    }
    // giveFriends
    return friends
  }
}
