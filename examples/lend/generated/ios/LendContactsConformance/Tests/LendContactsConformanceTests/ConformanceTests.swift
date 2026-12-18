// Generated lend.contacts/conformanceTests from lend.contacts@0.1.0 key 0cc5ca78cb3a by ios@1.0.0. Do not edit.
import XCTest
import AppRuntime
import LendContactsContract
import DeviceContacts

/// Runs the contract kit of lend.contacts against the module people wrote: one `PORT-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
  func test_contract() async throws {
    try await LendContactsContract.run { makeLendContacts(environment: AppEnvironment(testing: true)) }
  }
}
