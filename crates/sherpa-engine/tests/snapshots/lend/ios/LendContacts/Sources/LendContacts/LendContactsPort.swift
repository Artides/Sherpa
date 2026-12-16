// sherpa: generated lend.contacts/port from lend.contacts@0.1.0 key 60ccd4b4faa2 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// The errors of lend.contacts. The raw value is the error's ID in the IR.
public enum LendContactsError: String, Error, CaseIterable, Sendable {
  /// The user refused access to contacts.
  case denied = "Denied"
  /// The user closed the picker without choosing.
  case cancelled = "Cancelled"
}

/// Lets the user pick one contact and gives its name.
public protocol LendContactsPort: Sendable {
  /// Shows the phone's picker and gives the one contact chosen.
  /// - Raises `Denied`, with effect none.
  /// - Raises `Cancelled`, with effect none.
  func pick() async throws(LendContactsError) -> LendContacts.Picked
}
