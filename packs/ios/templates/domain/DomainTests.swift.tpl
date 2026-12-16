import XCTest
import SherpaRuntime
@testable import {{ file.id | pascal }}

/// The vectors of {{ file.id }}: each pair of state and event of each lifecycle, and values on both
/// sides of each invariant.
final class DomainTests: XCTestCase {
  private func vectors() throws -> JSONValue {
    let url = try XCTUnwrap(Bundle.module.url(forResource: "vectors", withExtension: "json"))
    return try Wire.decoder().decode(JSONValue.self, from: Data(contentsOf: url))
  }
{% for l in file.data.lifecycles | default([]) %}

  /// The transitions of {{ l.id }}.
  func test_lifecycle_{{ l.id }}() throws {
    let all = try vectors()
    var sample = try XCTUnwrap(all["samples"].items.first { $0["type"].string == {{ l.subject.type | literal }} }?["value"].members)
    for pair in all["machines"].items where pair["machine"].string == {{ l.id | literal }} {
      let outcomes = pair["outcomes"].items
      guard outcomes.count <= 1, let state = pair["state"].string, let name = pair["event"].string else { continue }
      sample[{{ l.subject.field | literal }}] = .string(state)
      let subject = try Wire.decode({{ l.subject.type | native }}.self, from: .object(sample))
      let event = try XCTUnwrap({{ l.id | pascal }}.Event(rawValue: name))
      let after = {{ l.id | pascal }}.apply(event, to: subject)
      let to = outcomes.first?["to"].string
      XCTAssertEqual(after?.{{ l.subject.field | escape }}.rawValue, to, "{{ l.id }}: \(name) in \(state)")
    }
  }
{% endfor %}
{% for t in file.data.types if t.entity is defined or t.value is defined %}
{% set d = t.entity if t.entity is defined else t.value %}
{% if d.invariants | default([]) %}

  /// The invariants of {{ d.id }}.
  func test_invariants_{{ d.id }}() throws {
    for item in try vectors()["invariants"].items where item["type"].string == {{ d.id | literal }} {
      let subject = try Wire.decode({{ d.id | pascal }}.self, from: item["value"])
      XCTAssertEqual(subject.brokenInvariant(), item["breaks"].string, "{{ d.id }} \(Wire.line(item["value"]))")
    }
  }
{% endif %}
{% endfor %}
}
