import Foundation
import Observation
import SherpaRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The state holder of LoanList. The loans that are lent or due, due ones first.
@MainActor
@Observable
public final class LoanListModel: LoanListModeling {
  public private(set) var phase: LoanListPhase
  public private(set) var loans: [LendDomain.Loan]
  public private(set) var failure: String

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort, navigate: @escaping @MainActor (LendLoansRoute) async -> Void) {
    fatalError("sherpa: not generated")
  }

  public func isVisible(_ node: LoanListNode) -> Bool { fatalError("sherpa: not generated") }

  public func isEnabled(_ node: LoanListNode) -> Bool { fatalError("sherpa: not generated") }

  public func start() async { fatalError("sherpa: not generated") }

  public func send(_ event: LoanListEvent) async { fatalError("sherpa: not generated") }
}
