// Generated lend.loans/useCase/returnLoan from lend.loans@0.1.0 key c1530d883f5c by ios@1.0.0. Do not edit.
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
    // giveBack: a loan already returned or lost is NotOnLoan.
    guard let changed = LoanLifecycle.apply(.markReturned, to: loan) else {
      throw LendLoansError.notOnLoan
    }
    // storeReturned
    let saved: LendDomain.Loan
    do throws(LendLoanStoreError) {
      saved = try await store.saveLoan(loan: changed)
    } catch {
      switch error {
      case .timedOut: throw LendLoansError.saveUncertain
      case .unavailable: throw LendLoansError.saveFailed
      }
    }
    // cancelReturned
    do throws(LendRemindersError) {
      try await reminders.cancel(loanId: saved.id)
    } catch {
      throw LendLoansError.reminderFailed
    }
    // giveReturned
    return saved
  }
}
