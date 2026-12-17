// Generated lend.clock/timed from lend.clock@0.1.0 key a00157e4c774 by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime

/// lend.clock with the time limits of the IR: a call that takes longer than its limit gives the
/// error the IR names for it.
public struct TimedLendClockPort: LendClockPort {
  private let wrapped: any LendClockPort

  public init(_ wrapped: any LendClockPort) {
    self.wrapped = wrapped
  }

  public func now() async throws(LendClockError) -> Date {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 1000, onTimeout: LendClockError.unavailable) { () async throws(LendClockError) -> Date in
      try await wrapped.now()
    }
  }
}
