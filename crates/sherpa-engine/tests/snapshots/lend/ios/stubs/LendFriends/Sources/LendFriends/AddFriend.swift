import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// Saves a friend whose name no other friend has, ignoring case.
public struct AddFriend: Sendable {
  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort) {
    self.store = store
    self.contacts = contacts
  }

  /// Runs the steps of addFriend; it fails with InvalidName, DuplicateName, SaveFailed.
  /// - readExisting (call): Reads the friends already saved.
  /// - nameIsNew (check): No saved friend has the same name, ignoring case.
  /// - makeFriend (let): The new friend, with the contact reference when there is one.
  /// - validFriend (check): The name is not blank and at most 60 characters.
  /// - storeFriend (call): Saves the new friend.
  /// - giveSaved (return): Gives the friend as stored.
  public func callAsFunction(name: String, contact: String) async throws(LendFriendsError) -> LendDomain.Friend {
    fatalError("not implemented: generated stub")
  }
}
