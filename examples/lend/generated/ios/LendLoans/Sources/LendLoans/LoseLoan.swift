// Generated lend.loans/useCase/loseLoan from lend.loans@0.1.0 key f32bb6057b52 by ios@1.0.0. Do not edit.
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
    // giveUp: a loan already returned or lost is NotOnLoan.
    guard let changed = LoanLifecycle.apply(.markLost, to: loan) else {
      throw LendLoansError.notOnLoan
    }
    // storeLost
    let saved: LendDomain.Loan
    do throws(LendLoanStoreError) {
      saved = try await store.saveLoan(loan: changed)
    } catch {
      switch error {
      case .timedOut: throw LendLoansError.saveUncertain
      case .unavailable: throw LendLoansError.saveFailed
      }
    }
    // cancelLost
    do throws(LendRemindersError) {
      try await reminders.cancel(loanId: saved.id)
    } catch {
      throw LendLoansError.reminderFailed
    }
    // giveLost
    return saved
  }
}
