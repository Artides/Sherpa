{{header}}
import XCTest
{{#each requires}}
import {{Module}}
{{/each}}
@testable import {{ir.Module}}
{{#if viaRoot}}
@testable import {{root.Module}}
{{/if}}

/// One test per scenario of the IR. Each replays the steps the reference interpreter recorded
/// and compares screen, state, view-state, visible nodes and port calls after every step.
{{#if viaRoot}}
/// End to end: the feature is reached through the composition root of the app, as a host reaches it.
final class EndToEnd{{Alias}}Tests: XCTestCase {
{{else}}
final class ScenarioTests: XCTestCase {
{{/if}}
{{#each scenarios}}
  /// {{title}}
  @MainActor func test_{{id}}() async throws { try await run("{{id}}") }

{{/each}}
  @MainActor
  private func run(_ scenario: String) async throws {
    let url = try XCTUnwrap(Bundle.module.url(forResource: "{{#if viaRoot}}vectors-{{alias}}{{else}}vectors{{/if}}", withExtension: "json"))
    let vectors = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    let all = vectors["scenarios"] as? [[String: Any]] ?? []
    let records = try XCTUnwrap(all.first { $0["id"] as? String == scenario }?["records"] as? [[String: Any]])
{{#each ports}}
    let {{as}} = Fake{{Port}}()
{{/each}}
{{#if viaRoot}}
    let flow = {{root.Module}}Root({{#each rootArgs sep=", "}}{{as}}: {{value}}{{/each}}).make{{Alias}}Flow()
{{else}}
    let flow = {{ir.Module}}Flow({{#each ports sep=", "}}{{as}}: {{as}}{{/each}})
{{/if}}

    for record in records {
      let step = record["step"] as? Int ?? -1
      let calls = record["calls"] as? [[String: Any]] ?? []
      for call in calls {
        let parts = (call["operation"] as? String ?? "").split(separator: ".").map(String.init)
        let returns = call["returns"].map { try? JSONSerialization.data(withJSONObject: $0, options: [.fragmentsAllowed]) } ?? nil
        switch parts.first {
{{#each ports}}
        case "{{as}}": await {{as}}.script(.init(operation: parts.last ?? "", returns: returns, fails: call["fails"] as? String))
{{/each}}
        default: XCTFail("\(scenario), step \(step): the vectors script a call to an unknown port: \(parts)")
        }
      }

      let action = record["action"] as? [String: Any] ?? [:]
      switch action["kind"] as? String {
      case "start":
        let params = action["params"] as? [String: Any] ?? [:]
        switch action["screen"] as? String {
{{#each screens}}
        case "{{id}}": await flow.open{{Id}}({{#each params sep=", "}}{{name}}: try value(params["{{id}}"]){{/each}})
{{/each}}
        default: XCTFail("\(scenario), step \(step): unknown screen")
        }
        _ = params
      case "send":
        let name = action["event"] as? String ?? ""
        let args = action["args"] as? [String: Any] ?? [:]
        switch flow.stack.last {
{{#each screens}}
        case .{{camel}}(let model)?:
          switch name {
{{#each events}}
          case "{{id}}": await model.send(.{{name}}{{#if params}}({{#each params sep=", "}}{{name}}: try value(args["{{id}}"]){{/each}}){{/if}})
{{/each}}
          default: XCTFail("\(scenario), step \(step): the screen {{id}} has no event \(name)")
          }
{{/each}}
        case nil: XCTFail("\(scenario), step \(step): no screen is open")
        }
        _ = args
      default: break
      }

      var actual: [String: Any] = ["stack": flow.stack.map(\.id)]
      switch flow.stack.last {
{{#each screens}}
      case .{{camel}}(let model)?:
        actual["screen"] = "{{id}}"
        actual["state"] = model.phase.rawValue
{{#if fields}}
        actual["viewState"] = [{{#each fields sep=", "}}"{{id}}": try json(model.{{name}}){{/each}}] as [String: Any]
{{else}}
        actual["viewState"] = [String: Any]()
{{/if}}
{{#if derived}}
        actual["derived"] = [{{#each derived sep=", "}}"{{id}}": try json(model.{{name}}){{/each}}] as [String: Any]
{{else}}
        actual["derived"] = [String: Any]()
{{/if}}
        actual["visible"] = {{Id}}Node.allCases.filter { model.isVisible($0) }.map(\.rawValue)
{{/each}}
      case nil: break
      }
      var made: [[String: Any]] = []
{{#each ports}}
      for call in await {{as}}.takeCalls() {
        made.append(["operation": "{{as}}.\(call.operation)", "args": try JSONSerialization.jsonObject(with: call.args)])
      }
      let misuse{{Port}} = await {{as}}.misuse
      XCTAssertEqual(misuse{{Port}}, [], "\(scenario), step \(step): {{as}} was used in a way the scenario does not script")
      let left{{Port}} = await {{as}}.unanswered
      XCTAssertEqual(left{{Port}}, 0, "\(scenario), step \(step): \(left{{Port}}) scripted answer(s) of {{as}} were never asked for")
{{/each}}
      actual["calls"] = made

      // What was observed, for the engine: it compares the targets with each other on these lines.
      print("SHERPA-OBSERVED " + text(["suite": "{{#if viaRoot}}e2e:{{alias}}{{else}}{{ir.id}}{{/if}}", "scenario": scenario, "step": step, "observed": actual]))

      var expected: [String: Any] = [:]
      for key in ["stack", "screen", "state", "viewState", "derived", "visible"] { expected[key] = record[key] }
      expected["calls"] = calls.map { ["operation": $0["operation"] ?? "", "args": $0["args"] ?? [String: Any]()] }
      for key in expected.keys.sorted() where !same(actual[key], expected[key]) {
        XCTFail("\(scenario), step \(step) (\(text(action))): \(key) is \(text(actual[key])) and the IR says \(text(expected[key]))")
      }
    }
  }

  private func same(_ a: Any?, _ b: Any?) -> Bool {
    (a as? NSObject)?.isEqual(b) ?? (a == nil && b == nil)
  }

  private func text(_ any: Any?) -> String {
    guard let any else { return "nothing" }
    let data = try? JSONSerialization.data(withJSONObject: any, options: [.sortedKeys, .fragmentsAllowed])
    return data.map { String(decoding: $0, as: UTF8.self) } ?? "\(any)"
  }

  private func value<T: Decodable>(_ any: Any?) throws -> T {
    let data = try JSONSerialization.data(withJSONObject: [any ?? NSNull()])
    return try JSONDecoder().decode([T].self, from: data)[0]
  }

  private func json<T: Encodable>(_ value: T) throws -> Any {
    let data = try JSONEncoder().encode([value])
    return (try JSONSerialization.jsonObject(with: data) as! [Any])[0]
  }
}
