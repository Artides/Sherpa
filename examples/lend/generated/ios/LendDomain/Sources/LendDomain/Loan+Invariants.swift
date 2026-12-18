// Generated lend.domain/invariants/Loan from lend.domain@0.1.0 key 12533b8b2845 by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime

extension Loan {
  /// The ID of the first invariant of Loan that does not hold, in the order the IR declares
  /// them; nil when every one holds.
  /// - thingNamed: What was lent is not blank and at most 80 characters (G-1).
  /// - noteShort: A note has at most 280 characters (G-3).
  /// - dueAfterLent: The due date is not before the lent date and at most 365 days after it (G-4).
  public func brokenInvariant() -> String? {
    let trimmed = thing.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.isEmpty || thing.unicodeScalars.count > 80 {
      return "thingNamed"
    }
    if (note ?? "").unicodeScalars.count > 280 {
      return "noteShort"
    }
    let lentMs = Int64((lentOn.timeIntervalSince1970 * 1000).rounded())
    let dueMs = Int64((dueOn.timeIntervalSince1970 * 1000).rounded())
    let yearMs: Int64 = 31_536_000_000
    if dueMs < lentMs || dueMs - lentMs > yearMs {
      return "dueAfterLent"
    }
    return nil
  }
}
