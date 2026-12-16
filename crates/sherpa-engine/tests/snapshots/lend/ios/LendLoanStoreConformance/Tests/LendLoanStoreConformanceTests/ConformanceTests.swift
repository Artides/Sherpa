// sherpa: generated lend.loan-store/conformanceTests from lend.loan-store@0.1.0 key 797063c1207e by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
import LendLoanStoreContract
import LoanStore

/// Runs the contract kit of lend.loan-store against the module people wrote: one `SHERPA-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
  func test_contract() async throws {
    try await LendLoanStoreContract.run { makeLendLoanStore(environment: SherpaEnvironment(testing: true)) }
  }
}
