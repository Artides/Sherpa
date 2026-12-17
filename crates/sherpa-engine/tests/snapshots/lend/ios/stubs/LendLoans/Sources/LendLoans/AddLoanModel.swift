import Foundation
import Observation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The state holder of AddLoan. Records a thing lent to one saved friend.
@MainActor
@Observable
public final class AddLoanModel: AddLoanModeling {
  public private(set) var phase: AddLoanPhase
  public private(set) var friends: [LendDomain.Friend]
  public private(set) var thing: String
  public private(set) var friend: LendDomain.Friend
  public private(set) var dueDays: Int
  public private(set) var failure: String
  public var canSave: Bool { fatalError("not implemented: generated stub") }

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort, navigate: @escaping @MainActor (LendLoansRoute) async -> Void) {
    fatalError("not implemented: generated stub")
  }

  public func isVisible(_ node: AddLoanNode) -> Bool { fatalError("not implemented: generated stub") }

  public func isEnabled(_ node: AddLoanNode) -> Bool { fatalError("not implemented: generated stub") }

  public func start() async { fatalError("not implemented: generated stub") }

  public func send(_ event: AddLoanEvent) async { fatalError("not implemented: generated stub") }
}
