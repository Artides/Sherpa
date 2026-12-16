// sherpa: generated lend.domain/type/Friend from lend.domain@0.1.0 key 4eaa27df93d3 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// Someone things are lent to.
public struct Friend: Codable, Hashable, Sendable {
  /// How the store finds the friend again; empty for a friend not yet saved.
  public var id: String
  /// The friend's name, as picked from contacts or typed.
  public var name: String
  /// An opaque reference to the contact the name was picked from.
  public var contact: String?

  public init(id: String, name: String, contact: String? = nil) {
    self.id = id
    self.name = name
    self.contact = contact
  }

  /// The value that identifies it.
  public var identity: String { id }
}
