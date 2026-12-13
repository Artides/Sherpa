{{header}}
import ConsumerKit
import Foundation
import XCTest
import {{library.name}}

{{#each library.overrides}}
/// The contract the library ships, run on the consumer's own {{Port}}: one SHERPA-CONTRACT line per call, which the engine checks.
final class OverrideTests: XCTestCase {
  func test_contract() async {
    let lines = await {{Port}}Contract.observe {
      Consumer{{Port}}(files: FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString))
    }
    for line in lines { print(line) }
  }
}
{{/each}}
