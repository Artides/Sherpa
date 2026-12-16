// sherpa: generated lend.reminders/portDefault from lend.reminders@0.1.0 key 0c46a47d0c41 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import LendDomain

/// lend.reminders when the app has no implementation of it on this platform: the port is optional,
/// so each call gives the default the IR declares for it, or else the first error it may raise.
public struct DefaultLendRemindersPort: LendRemindersPort {
  public init() {}

  public func schedule(loan: LendDomain.Loan) async throws(LendRemindersError) -> Bool {
    return Wire.constant("false", as: Bool.self)
  }

  public func cancel(loanId: String) async throws(LendRemindersError) -> Void {
    throw .unavailable
  }
}
