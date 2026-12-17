import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// Records that a lent thing came back and cancels its reminder.
public struct ReturnLoan: Sendable {
  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
  }

  /// Runs the steps of returnLoan; it fails with NotOnLoan, SaveFailed, SaveUncertain, ReminderFailed.
  /// - giveBack (apply): The loan becomes returned.
  /// - storeReturned (call): Saves the loan as returned.
  /// - cancelReturned (call): No reminder for a returned loan.
  /// - giveReturned (return): Gives the loan as stored.
  public func callAsFunction(loan: LendDomain.Loan) async throws(LendLoansError) -> LendDomain.Loan {
    fatalError("not implemented: generated stub")
  }
}
