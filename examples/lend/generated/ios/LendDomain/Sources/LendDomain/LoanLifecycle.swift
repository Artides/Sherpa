// Generated lend.domain/lifecycle/LoanLifecycle from lend.domain@0.1.0 key 7a0e04b08fb8 by ios@1.0.0. Do not edit.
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
    let next: LendDomain.LoanStatus?
    switch (event, subject.status) {
    case (.reachDue, .lent):
      next = .due
    case (.markReturned, .lent), (.markReturned, .due):
      next = .returned
    case (.markLost, .lent), (.markLost, .due):
      next = .lost
    case (.extend, .lent), (.extend, .due):
      next = .lent
    default:
      next = nil
    }
    guard let status = next else { return nil }
    var after = subject
    after.status = status
    return after
  }
}
