// Generated lend.clock/conformanceTests from lend.clock@0.1.0 key 70a8d88ac296 by ios@1.0.0. Do not edit.
import XCTest
import AppRuntime
import LendClockContract
import SystemClock

/// Runs the contract kit of lend.clock against the module people wrote: one `PORT-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
  func test_contract() async throws {
    try await LendClockContract.run { makeLendClock(environment: AppEnvironment(testing: true)) }
  }
}
