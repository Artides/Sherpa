import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// Gives the loans that are lent or due.
public struct LoadLoans: Sendable {
  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
  }

  /// Runs the steps of loadLoans; it fails with LoadFailed.
  /// - readLoans (call): Reads every stored loan.
  /// - giveOpen (return): Keeps the loans that are lent or due.
  public func callAsFunction() async throws(LendLoansError) -> [LendDomain.Loan] {
    fatalError("not implemented: generated stub")
  }
}
