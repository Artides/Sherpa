// sherpa: generated lend.reminders/conformanceTests from lend.reminders@0.1.0 key e50a6b755207 by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
import LendRemindersContract
import Reminders

/// Runs the contract kit of lend.reminders against the module people wrote: one `SHERPA-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
  func test_contract() async throws {
    try await LendRemindersContract.run { makeLendReminders(environment: SherpaEnvironment(testing: true)) }
  }
}
