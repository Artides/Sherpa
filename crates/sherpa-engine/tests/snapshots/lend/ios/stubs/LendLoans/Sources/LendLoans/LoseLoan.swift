import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// Records that a lent thing is not coming back and cancels its reminder.
public struct LoseLoan: Sendable {
  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
  }

  /// Runs the steps of loseLoan; it fails with NotOnLoan, SaveFailed, SaveUncertain, ReminderFailed.
  /// - giveUp (apply): The loan becomes lost.
  /// - storeLost (call): Saves the loan as lost.
  /// - cancelLost (call): No reminder for a lost loan.
  /// - giveLost (return): Gives the loan as stored.
  public func callAsFunction(loan: LendDomain.Loan) async throws(LendLoansError) -> LendDomain.Loan {
    fatalError("not implemented: generated stub")
  }
}
