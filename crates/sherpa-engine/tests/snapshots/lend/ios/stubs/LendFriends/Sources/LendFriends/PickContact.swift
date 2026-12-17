import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// Lets the user pick one contact and gives its name and reference.
public struct PickContact: Sendable {
  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort) {
    self.store = store
    self.contacts = contacts
  }

  /// Runs the steps of pickContact; it fails with ContactsDenied, PickCancelled.
  /// - showPicker (call): Shows the phone's contact picker.
  /// - givePicked (return): Gives the contact picked.
  public func callAsFunction() async throws(LendFriendsError) -> LendContacts.Picked {
    fatalError("not implemented: generated stub")
  }
}
