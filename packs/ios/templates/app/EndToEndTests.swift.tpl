{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set fir = item.ir %}
import XCTest
import SherpaRuntime
import SherpaTesting
@testable import {{ name }}{{ m.imports(file.requires) }}{% for r in file.requires if r.kind == "port" %}{{ "\n" }}import {{ r.ir | pascal }}Testing{% endfor %}


/// The scenarios of {{ fir }} replayed through the app's root, with every port scripted under the
/// alias {{ fir }} gives it. Each step prints one `SHERPA-OBSERVED` line in the suite
/// `e2e:{{ item.alias }}`.
@MainActor
final class {{ item.alias | pascal }}EndToEndTests: XCTestCase {
{% for sc in item.scenarios | default([]) %}
  func test_{{ sc }}() async throws { try await replay({{ sc | literal }}) }

{% endfor %}
  private func replay(_ id: String) async throws {
    let vectors = try Vectors({{ (item.alias ~ ".vectors") | literal }}, in: .module)
    let script = Script()
{% macro alias_in_feature(ir) %}{% for pf in project.files if pf.id == fir %}{% for r in pf.requires if r.ir == ir %}{{ r.alias }}{% endfor %}{% endfor %}{% endmacro %}
    let root = {{ name }}Root({% for alias, p in app.ports | items %}{% set fa = alias_in_feature(p.ir) %}{{ alias | escape }}: {% if p.scope == "feature" %}{ {% endif %}Fake{{ p.ir | pascal }}Port(script: script, alias: {{ (fa if fa else alias) | literal }}){% if p.scope == "feature" %} }{% endif %}{% if not loop.last %}, {% endif %}{% endfor %})
    let flow = root.attach{{ item.alias | pascal }}()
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
        "suite": .string({{ ("e2e:" ~ item.alias) | literal }}), "scenario": .string(id), "step": .number(Double(step)),
        "observed": .object(observed),
      ]))
    }
  }
}
