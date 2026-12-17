import Foundation
import AppRuntime

extension Friend {
  /// The ID of the first invariant of Friend that does not hold, in the order the IR declares
  /// them; nil when every one holds.
  /// - nameShort: A friend's name is not blank and at most 60 characters (G-2).
  public func brokenInvariant() -> String? {
    fatalError("not implemented: generated stub")
  }
}
