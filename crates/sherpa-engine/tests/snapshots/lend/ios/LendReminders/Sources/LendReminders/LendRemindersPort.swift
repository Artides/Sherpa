// sherpa: generated lend.reminders/port from lend.reminders@0.1.0 key 3599c4d928b2 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import LendDomain

/// The errors of lend.reminders. The raw value is the error's ID in the IR.
public enum LendRemindersError: String, Error, CaseIterable, Sendable {
  /// The phone did not answer; no reminder was changed.
  case unavailable = "Unavailable"
}

/// Reminds the user on a loan's due date; may be off.
public protocol LendRemindersPort: Sendable {
  /// Asks for one reminder at 09:00 on the loan's due date; answers whether it was scheduled.
  /// - Raises `Unavailable`, with effect none.
  func schedule(loan: LendDomain.Loan) async throws(LendRemindersError) -> Bool
  /// Cancels the loan's reminder, if any.
  /// - Raises `Unavailable`, with effect none.
  func cancel(loanId: String) async throws(LendRemindersError) -> Void
}
