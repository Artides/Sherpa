// Generated lend.loans/useCase/lendThing from lend.loans@0.1.0 key b05f245f424a by ios@1.0.0. Do not edit.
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
    // readClock
    let now: Date
    do throws(LendClockError) {
      now = try await clock.now()
    } catch {
      throw LendLoansError.saveFailed
    }
    // makeDraft: due after whole days of 24 hours.
    let dueOn = now.addingTimeInterval(TimeInterval(dueDays) * 24 * 3600)
    let draft = LendDomain.Loan(id: "", thing: thing, friend: friend, lentOn: now, dueOn: dueOn, status: .lent)
    // validDraft
    if draft.brokenInvariant() != nil {
      throw LendLoansError.invalidLoan
    }
    // storeIt
    let saved: LendDomain.Loan
    do throws(LendLoanStoreError) {
      saved = try await store.saveLoan(loan: draft)
    } catch {
      switch error {
      case .timedOut: throw LendLoansError.saveUncertain
      case .unavailable: throw LendLoansError.saveFailed
      }
    }
    // remind: whether the reminder was scheduled changes nothing here.
    do throws(LendRemindersError) {
      _ = try await reminders.schedule(loan: saved)
    } catch {
      throw LendLoansError.reminderFailed
    }
    // giveSaved
    return saved
  }
}
