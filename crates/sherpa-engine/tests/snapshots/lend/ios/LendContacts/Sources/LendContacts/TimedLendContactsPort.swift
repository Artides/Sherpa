// sherpa: generated lend.contacts/timed from lend.contacts@0.1.0 key aaf026237a19 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// lend.contacts with the time limits of the IR: a call that takes longer than its limit gives the
/// error the IR names for it.
public struct TimedLendContactsPort: LendContactsPort {
  private let wrapped: any LendContactsPort

  public init(_ wrapped: any LendContactsPort) {
    self.wrapped = wrapped
  }

  public func pick() async throws(LendContactsError) -> LendContacts.Picked {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 600000, onTimeout: LendContactsError.cancelled) { () async throws(LendContactsError) -> LendContacts.Picked in
      try await wrapped.pick()
    }
  }
}
