// Generated lend.friends/useCase/pickContact from lend.friends@0.1.0 key 61d1569cdb9f by ios@1.0.0. Do not edit.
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
    // showPicker: Cancelled is PickCancelled, Denied is ContactsDenied.
    let picked: LendContacts.Picked
    do throws(LendContactsError) {
      picked = try await contacts.pick()
    } catch {
      switch error {
      case .cancelled: throw LendFriendsError.pickCancelled
      case .denied: throw LendFriendsError.contactsDenied
      }
    }
    // givePicked
    return picked
  }
}
