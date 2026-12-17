import Foundation
import Observation
import AppRuntime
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
    fatalError("not implemented: generated stub")
  }

  public func isVisible(_ node: LoanListNode) -> Bool { fatalError("not implemented: generated stub") }

  public func isEnabled(_ node: LoanListNode) -> Bool { fatalError("not implemented: generated stub") }

  public func start() async { fatalError("not implemented: generated stub") }

  public func send(_ event: LoanListEvent) async { fatalError("not implemented: generated stub") }
}
