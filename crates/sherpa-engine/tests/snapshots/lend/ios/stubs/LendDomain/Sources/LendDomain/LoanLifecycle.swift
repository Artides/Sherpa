import Foundation
import AppRuntime

/// Lent, then due, then returned or lost; a due date can be pushed later.
public enum LoanLifecycle {
  /// The events of LoanLifecycle.
  public enum Event: String, CaseIterable, Sendable {
    /// The due date has come.
    case reachDue = "reachDue"
    /// The user says the thing came back.
    case markReturned = "markReturned"
    /// The user says the thing is not coming back.
    case markLost = "markLost"
    /// The user gives the friend more time.
    case extend = "extend"
  }

  /// `subject` after `event`, with its `status` moved as the transitions say; nil when
  /// the event is ignored in the subject's state.
  /// - fallsDue: reachDue from lent to due
  /// - comesBack: markReturned from lent, due to returned
  /// - isLost: markLost from lent, due to lost
  /// - extended: extend from lent, due to lent
  public static func apply(_ event: Event, to subject: LendDomain.Loan) -> LendDomain.Loan? {
    fatalError("not implemented: generated stub")
  }
}
