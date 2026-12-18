// Generated lend.contacts/portType/Picked from lend.contacts@0.1.0 key d343ecbda63e by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime

/// The one contact the user picked.
public struct Picked: Codable, Hashable, Sendable {
  /// The contact's display name.
  public var name: String
  /// An opaque reference to the contact; it says nothing about the person.
  public var reference: String

  public init(name: String, reference: String) {
    self.name = name
    self.reference = reference
  }
}
