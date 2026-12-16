// sherpa: generated lend.contacts/conformanceTests from lend.contacts@0.1.0 key 098e48d3a5c4 by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
import LendContactsContract
import Contacts

/// Runs the contract kit of lend.contacts against the module people wrote: one `SHERPA-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
  func test_contract() async throws {
    try await LendContactsContract.run { makeLendContacts(environment: SherpaEnvironment(testing: true)) }
  }
}
