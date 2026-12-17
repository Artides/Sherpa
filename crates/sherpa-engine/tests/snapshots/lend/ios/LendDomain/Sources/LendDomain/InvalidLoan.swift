// sherpa: generated lend.domain/domainError/InvalidLoan from lend.domain@0.1.0 key 699e007492d4 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// A loan that breaks one of its rules.
public struct InvalidLoan: Error, Codable, Hashable, Sendable {
  /// The ID of the invariant that does not hold.
  public var invariant: String

  public init(invariant: String) {
    self.invariant = invariant
  }
}
