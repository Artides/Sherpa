// sherpa: generated lend.reminders/timed from lend.reminders@0.1.0 key 232a35210608 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import LendDomain

/// lend.reminders with the time limits of the IR: a call that takes longer than its limit gives the
/// error the IR names for it.
public struct TimedLendRemindersPort: LendRemindersPort {
  private let wrapped: any LendRemindersPort

  public init(_ wrapped: any LendRemindersPort) {
    self.wrapped = wrapped
  }

  public func schedule(loan: LendDomain.Loan) async throws(LendRemindersError) -> Bool {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 1000, onTimeout: LendRemindersError.unavailable) { () async throws(LendRemindersError) -> Bool in
      try await wrapped.schedule(loan: loan)
    }
  }

  public func cancel(loanId: String) async throws(LendRemindersError) -> Void {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 1000, onTimeout: LendRemindersError.unavailable) { () async throws(LendRemindersError) -> Void in
      try await wrapped.cancel(loanId: loanId)
    }
  }
}
