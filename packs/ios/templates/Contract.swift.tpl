{{header}}
import Foundation
{{#each requires}}
import {{Module}}
{{/each}}

/// The contract of {{ir.Port}} as calls to make. The engine chose them from the port IR and checks
/// the postconditions on what this prints; an implementation passes when the engine says so.
public enum {{ir.Port}}Contract {
  /// The cases, as JSON: each is a list of calls made on a new implementation.
  // swift-format-ignore
  public static let cases = #"{{contractCases}}"#

  /// Runs every case and gives one line of JSON per call, each starting with the marker the engine looks for.
  public static func observe(_ make: @Sendable () async throws -> any {{ir.Port}}) async -> [String] {
    var lines: [String] = []
    let all = (try? JSONSerialization.jsonObject(with: Data(cases.utf8))) as? [[String: Any]] ?? []
    for item in all {
      let name = item["id"] as? String ?? ""
      guard let implementation = try? await make() else {
        lines.append(line(["case": name, "error": "undeclared: the implementation could not be made"]))
        continue
      }
      for (index, call) in (item["calls"] as? [[String: Any]] ?? []).enumerated() {
        let operation = call["operation"] as? String ?? ""
        let args = call["args"] as? [String: Any] ?? [:]
        var seen: [String: Any] = ["case": name, "call": index, "operation": operation, "args": args]
        do {
          switch operation {
{{#each operations}}
          case "{{id}}":
{{#each input}}
            let {{name}}: {{typeNative}} = try value(args["{{id}}"])
{{/each}}
{{#if returnsValue}}
            seen["result"] = try json(try await implementation.{{name}}({{#each input sep=", "}}{{name}}: {{name}}{{/each}}))
{{else}}
            try await implementation.{{name}}({{#each input sep=", "}}{{name}}: {{name}}{{/each}})
{{/if}}
{{/each}}
          default:
            seen["error"] = "undeclared: the port has no operation \(operation)"
          }
        } catch let error as {{ir.Port}}Error {
          seen["error"] = error.rawValue
        } catch {
          // Not an error of the implementation, which can throw no other: the arguments or the result are no JSON of their type.
          seen["error"] = "undeclared: \(error)"
        }
        lines.append(line(seen))
      }
    }
    return lines
  }

  public static let marker = "SHERPA-CONTRACT "

  private static func line(_ seen: [String: Any]) -> String {
    let data = (try? JSONSerialization.data(withJSONObject: seen, options: [.sortedKeys])) ?? Data("{}".utf8)
    return marker + String(decoding: data, as: UTF8.self)
  }

  private static func value<T: Decodable>(_ any: Any?) throws -> T {
    let data = try JSONSerialization.data(withJSONObject: [any ?? NSNull()])
    return try JSONDecoder().decode([T].self, from: data)[0]
  }

  private static func json<T: Encodable>(_ value: T) throws -> Any {
    let data = try JSONEncoder().encode([value])
    return (try JSONSerialization.jsonObject(with: data) as! [Any])[0]
  }
}
