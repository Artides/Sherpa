import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// Gives every saved friend.
public struct LoadFriends: Sendable {
  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort) {
    self.store = store
    self.contacts = contacts
  }

  /// Runs the steps of loadFriends; it fails with LoadFailed.
  /// - readFriends (call): Reads every stored friend.
  /// - giveFriends (return): Gives the friends read.
  public func callAsFunction() async throws(LendFriendsError) -> [LendDomain.Friend] {
    fatalError("not implemented: generated stub")
  }
}
