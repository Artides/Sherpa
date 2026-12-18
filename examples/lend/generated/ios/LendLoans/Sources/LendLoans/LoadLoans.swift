// Generated lend.loans/useCase/loadLoans from lend.loans@0.1.0 key e6a73cf36865 by ios@1.0.0. Do not edit.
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
    // readLoans
    let all: [LendDomain.Loan]
    do throws(LendLoanStoreError) {
      all = try await store.listLoans()
    } catch {
      throw LendLoansError.loadFailed
    }
    // giveOpen
    return all.filter { $0.status == .lent || $0.status == .due }
  }
}
