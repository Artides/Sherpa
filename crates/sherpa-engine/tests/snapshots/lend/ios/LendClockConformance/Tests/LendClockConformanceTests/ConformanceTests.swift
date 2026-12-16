// sherpa: generated lend.clock/conformanceTests from lend.clock@0.1.0 key d82fae5b9005 by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
import LendClockContract
import Clock

/// Runs the contract kit of lend.clock against the module people wrote: one `SHERPA-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
  func test_contract() async throws {
    try await LendClockContract.run { makeLendClock(environment: SherpaEnvironment(testing: true)) }
  }
}
