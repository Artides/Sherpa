// Generated lend.domain/invariants/Friend from lend.domain@0.1.0 key 1fb1707105ea by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime

extension Friend {
  /// The ID of the first invariant of Friend that does not hold, in the order the IR declares
  /// them; nil when every one holds.
  /// - nameShort: A friend's name is not blank and at most 60 characters (G-2).
  public func brokenInvariant() -> String? {
    let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.isEmpty || name.unicodeScalars.count > 60 {
      return "nameShort"
    }
    return nil
  }
}
