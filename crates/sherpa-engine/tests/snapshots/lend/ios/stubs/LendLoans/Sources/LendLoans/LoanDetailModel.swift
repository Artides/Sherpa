import Foundation
import Observation
import SherpaRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The state holder of LoanDetail. One loan, with actions to mark it returned or lost.
@MainActor
@Observable
public final class LoanDetailModel: LoanDetailModeling {
  public private(set) var phase: LoanDetailPhase
  public private(set) var current: LendDomain.Loan
  public private(set) var failure: String

  public init(loan: LendDomain.Loan, store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort, navigate: @escaping @MainActor (LendLoansRoute) async -> Void) {
    fatalError("sherpa: not generated")
  }

  public func isVisible(_ node: LoanDetailNode) -> Bool { fatalError("sherpa: not generated") }

  public func isEnabled(_ node: LoanDetailNode) -> Bool { fatalError("sherpa: not generated") }

  public func start() async { fatalError("sherpa: not generated") }

  public func send(_ event: LoanDetailEvent) async { fatalError("sherpa: not generated") }
}
