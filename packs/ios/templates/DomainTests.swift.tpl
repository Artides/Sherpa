{{header}}
import XCTest
@testable import {{ir.Module}}

/// The vectors of the domain IR: every pair of state and event of each machine, and values on both sides of each invariant.
final class DomainTests: XCTestCase {
  private func vectors() throws -> [String: Any] {
    let url = try XCTUnwrap(Bundle.module.url(forResource: "vectors", withExtension: "json"))
    return try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
  }

  private func value<T: Decodable>(_ any: Any?) throws -> T {
    let data = try JSONSerialization.data(withJSONObject: [any ?? NSNull()])
    return try JSONDecoder().decode([T].self, from: data)[0]
  }
{{#each machines}}

  /// {{title}}
  func test_machine_{{id}}() throws {
    let all = try vectors()
    var sample = try XCTUnwrap((all["samples"] as? [String: Any])?["{{subject.type}}"] as? [String: Any])
    for pair in (all["machines"] as? [[String: Any]] ?? []) where pair["machine"] as? String == "{{id}}" {
      let outcomes = pair["outcomes"] as? [[String: Any]] ?? []
      guard outcomes.count <= 1, let state = pair["state"] as? String, let name = pair["event"] as? String else { continue }
      sample["{{subject.field}}"] = state
      let subject: {{subject.type}} = try value(sample)
      let event = try XCTUnwrap({{Id}}.Event(rawValue: name))
      let after = {{Id}}.apply(event, to: subject)
      let to = outcomes.first?["to"] as? String
      XCTAssertEqual(after?.{{subject.field}}.rawValue, to, "{{id}}: \(name) in \(state) must \(to.map { "lead to \($0)" } ?? "be ignored")")
    }
  }
{{/each}}
{{#each checked}}

  /// The invariants of {{id}}.
  func test_invariants_{{id}}() throws {
    for item in (try vectors()["invariants"] as? [[String: Any]] ?? []) where item["type"] as? String == "{{id}}" {
      let subject: {{Id}} = try value(item["value"])
      XCTAssertEqual(subject.brokenInvariant(), item["broken"] as? String, "{{id}} \(item["value"] ?? "")")
    }
  }
{{/each}}
}
