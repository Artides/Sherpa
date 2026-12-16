// sherpa: generated lend.clock/port from lend.clock@0.1.0 key fe56740a25fe by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// The errors of lend.clock. The raw value is the error's ID in the IR.
public enum LendClockError: String, Error, CaseIterable, Sendable {
  /// The time could not be read.
  case unavailable = "Unavailable"
}

/// Gives the current time, so the core never reads a clock itself.
public protocol LendClockPort: Sendable {
  /// Gives the current time in UTC.
  /// - Raises `Unavailable`, with effect none.
  func now() async throws(LendClockError) -> Date
}
