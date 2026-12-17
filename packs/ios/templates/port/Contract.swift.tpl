{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation
import SherpaRuntime
import SherpaTesting
import {{ name }}{{ m.imports(file.requires) }}

/// The contract kit of {{ file.id }}: runs each case of the IR's contract against an
/// implementation and prints one `SHERPA-CONTRACT` line per call, for the engine to compare.
public enum {{ name }}Contract {
  /// Runs every case on the port `make` gives, a new one per case.
  public static func run(_ make: () -> any {{ name }}Port) async throws {
    let url = try requireCases()
    let all = try Wire.decoder().decode(JSONValue.self, from: Data(contentsOf: url))
    for c in all["cases"].items {
      let port = make()
      let id = c["id"].string ?? ""
      for (index, call) in c["calls"].items.enumerated() {
        await perform(port, case: id, call: index, operation: call["operation"].string ?? "", with: call["with"])
      }
    }
  }

  private static func requireCases() throws -> URL {
    guard let url = Bundle.module.url(forResource: "cases", withExtension: "json") else {
      throw CocoaError(.fileNoSuchFile)
    }
    return url
  }

  private static func line(_ id: String, _ index: Int, _ operation: String, _ args: JSONValue, _ outcome: (String, JSONValue)) {
    Observe.print("SHERPA-CONTRACT", .object([
      "case": .string(id), "call": .number(Double(index)), "operation": .string(operation),
      "args": args, outcome.0: outcome.1,
    ]))
  }

  private static func perform(_ port: any {{ name }}Port, case id: String, call index: Int, operation: String, with args: JSONValue) async {
    switch operation {
{% for o in file.data.operations %}
    case {{ o.id | literal }}:
      do {
        {{ "try await" if o.output == "unit" else "let result = try await" }} port.{{ o.id | escape }}({% for p in o.input %}{{ p.id | escape }}: Script.value(args[{{ p.id | literal }}], as: {{ p.type | native }}.self){% if not loop.last %}, {% endif %}{% endfor %})
        line(id, index, operation, args, ("result", {% if o.output == "unit" %}.null{% else %}Wire.json(result){% endif %}))
      } catch {
{% if o.raises | default([]) %}
        line(id, index, operation, args, ("error", .string(error.rawValue)))
{% else %}
        line(id, index, operation, args, ("error", .string("\(error)")))
{% endif %}
      }
{% endfor %}
    default:
      line(id, index, operation, args, ("error", .string("unknown operation")))
    }
  }
}
