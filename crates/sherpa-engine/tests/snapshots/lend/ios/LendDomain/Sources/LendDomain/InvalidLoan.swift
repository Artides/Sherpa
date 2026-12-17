// Generated lend.domain/domainError/InvalidLoan from lend.domain@0.1.0 key 6db809fa2e7c by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime

/// A loan that breaks one of its rules.
public struct InvalidLoan: Error, Codable, Hashable, Sendable {
  /// The ID of the invariant that does not hold.
  public var invariant: String

  public init(invariant: String) {
    self.invariant = invariant
  }
}
