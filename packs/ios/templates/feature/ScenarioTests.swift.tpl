{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import XCTest
import SherpaRuntime
import SherpaTesting
@testable import {{ name }}{{ m.imports(file.requires) }}{% for r in file.requires if r.kind == "port" %}{{ "\n" }}import {{ r.ir | pascal }}Testing{% endfor %}


/// The scenarios of {{ file.id }}, replayed step by step from the vectors. Each step prints one
/// `SHERPA-OBSERVED` line; the engine compares them with what the interpreter recorded.
@MainActor
final class ScenarioTests: XCTestCase {
{% for sc in file.data.scenarios | default([]) %}
  func test_{{ sc.id }}() async throws { try await replay({{ sc.id | literal }}) }

{% endfor %}
  private func replay(_ id: String) async throws {
    let vectors = try Vectors("vectors", in: .module)
    let script = Script()
    let flow = {{ name }}Flow({% for r in file.requires if r.kind == "port" %}{{ r.alias | escape }}: Fake{{ r.ir | pascal }}Port(script: script, alias: {{ r.alias | literal }}){% if not loop.last %}, {% endif %}{% endfor %})
    for (step, record) in vectors.records(of: id).enumerated() {
      await script.expect(record["calls"].items)
      let action = record["action"]
      if case .object(let start) = action["start"] {
        let opened = await flow.sherpaStart(start["screen"]?.string ?? "", start["with"] ?? .null)
        XCTAssertTrue(opened, "\(id) step \(step): no screen \(Wire.line(action))")
      } else if case .object(let send) = action["send"] {
        let sent = await flow.sherpaSend(send["event"]?.string ?? "", send["with"] ?? .null)
        XCTAssertTrue(sent, "\(id) step \(step): the screen on top has no event \(Wire.line(action))")
      }
      var observed = flow.sherpaObserved()
      observed["calls"] = .array(await script.calls())
      Observe.print("SHERPA-OBSERVED", .object([
        "suite": .string({{ file.id | literal }}), "scenario": .string(id), "step": .number(Double(step)),
        "observed": .object(observed),
      ]))
    }
  }
}
