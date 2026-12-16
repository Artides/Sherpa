{% set name = file.id | pascal %}
{% set impl = file.data.implementations[pack.target] if file.data.implementations is defined and pack.target in file.data.implementations else none %}
import XCTest
import SherpaRuntime
import {{ name }}Contract
{% if impl %}
import {{ impl.module | split("/") | last }}
{% endif %}

/// Runs the contract kit of {{ file.id }} against the module people wrote: one `SHERPA-CONTRACT`
/// line per call, compared by the engine.
final class ConformanceTests: XCTestCase {
{% if impl %}
  func test_contract() async throws {
    try await {{ name }}Contract.run { make{{ name }}(environment: SherpaEnvironment(testing: true)) }
  }
{% endif %}
}
