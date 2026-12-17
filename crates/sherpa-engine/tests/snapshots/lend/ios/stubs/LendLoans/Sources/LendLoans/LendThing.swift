import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// Records that a thing was lent to a friend and asks for its reminder.
public struct LendThing: Sendable {
  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
  }

  /// Runs the steps of lendThing; it fails with InvalidLoan, SaveFailed, SaveUncertain, ReminderFailed.
  /// - readClock (call): Takes the current time as the lent date.
  /// - makeDraft (let): The new loan, lent now and due after the days chosen.
  /// - validDraft (check): The thing is named and the due date is within a year.
  /// - storeIt (call): Saves the new loan.
  /// - remind (call): Schedules the reminder for the due date.
  /// - giveSaved (return): Gives the loan as stored.
  public func callAsFunction(thing: String, friend: LendDomain.Friend, dueDays: Int) async throws(LendLoansError) -> LendDomain.Loan {
    fatalError("not implemented: generated stub")
  }
}
