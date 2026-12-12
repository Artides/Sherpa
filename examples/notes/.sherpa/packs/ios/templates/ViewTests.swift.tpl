{{header}}
import SwiftUI
import UIKit
import XCTest
{{#each requires}}
import {{Module}}
{{/each}}
@testable import {{ir.Module}}

/// The view tests of {{ir.id}}. Each scenario is replayed as its scenario test replays it; after every step
/// the view of the screen on top is rendered in a window and its accessibility tree is read: the elements
/// with the ID of a node, in reading order, with what assistive technology says and whether they are enabled.
/// The tree is printed for the engine, which compares it with the tree it computed from the IR (views.json).
final class ViewTests: XCTestCase {
{{#each scenarios}}
  /// {{title}}
  @MainActor func test_view_{{id}}() async throws { try await run("{{id}}") }

{{/each}}
  @MainActor
  private func run(_ scenario: String) async throws {
    let suite = "{{ir.id}}"
    let records = try XCTUnwrap(try resource("vectors").first { $0["id"] as? String == scenario }?["records"] as? [[String: Any]])
    let expected = try XCTUnwrap(try resource("views").first { $0["id"] as? String == scenario }?["steps"] as? [[String: Any]])
{{#each ports}}
    let {{as}} = Fake{{Port}}()
{{/each}}
    let flow = {{ir.Module}}Flow({{#each ports sep=", "}}{{as}}: {{as}}{{/each}})

    for record in records {
      let step = record["step"] as? Int ?? -1
      for call in record["calls"] as? [[String: Any]] ?? [] {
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

      let view: AnyView
      switch flow.stack.last {
{{#each screens}}
      case .{{camel}}(let model)?: view = AnyView({{Id}}View(model: model))
{{/each}}
      case nil: continue
      }
      let want = expected.first { $0["step"] as? Int == step }?["tree"] as? [[String: Any]] ?? []
      let tree = read(view, want)
      print("SHERPA-VIEW " + text(["suite": suite, "scenario": scenario, "step": step, "tree": tree]))
      let ids = tree.map { "\($0["id"] ?? "")[\($0["item"] ?? "")]" }
      let wanted = want.map { "\($0["id"] ?? "")[\($0["item"] ?? "")]" }
      XCTAssertEqual(ids, wanted, "\(scenario), step \(step): the accessibility tree is not the one the IR says")
    }
  }

  /// The accessibility tree of a view: the elements whose identifier is a node of the IR, in reading order.
  /// The k-th element of a node under a list is given the k-th item key the IR expects for that node.
  @MainActor
  private func read(_ view: AnyView, _ want: [[String: Any]]) -> [[String: Any]] {
    let host = UIHostingController(rootView: view)
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 430, height: 932))
    window.rootViewController = host
    window.makeKeyAndVisible()
    host.view.layoutIfNeeded()
    var found: [[String: Any]] = []
    var seen = Set<ObjectIdentifier>()
    func walk(_ element: NSObject) {
      guard seen.insert(ObjectIdentifier(element)).inserted else { return }
      let id = (element as? UIAccessibilityIdentification)?.accessibilityIdentifier ?? ""
      if !id.isEmpty {
        found.append([
          "id": id, "label": element.accessibilityLabel ?? "",
          "enabled": !element.accessibilityTraits.contains(.notEnabled),
        ])
      }
      for child in element.accessibilityElements as? [NSObject] ?? [] { walk(child) }
      let count = element.accessibilityElementCount()
      if count != NSNotFound && count > 0 {
        for index in 0..<count { if let child = element.accessibilityElement(at: index) as? NSObject { walk(child) } }
      }
      if let view = element as? UIView { for sub in view.subviews { walk(sub) } }
    }
    walk(host.view)
    var occurrences: [String: Int] = [:]
    return found.map { entry in
      var entry = entry
      let id = entry["id"] as? String ?? ""
      let items = want.filter { $0["id"] as? String == id }.compactMap { $0["item"] as? String }
      let k = occurrences[id, default: 0]
      occurrences[id] = k + 1
      if k < items.count { entry["item"] = items[k] }
      if let expected = want.first(where: { $0["id"] as? String == id }), expected["enabled"] == nil { entry["enabled"] = nil }
      return entry
    }
  }

  private func resource(_ name: String) throws -> [[String: Any]] {
    let url = try XCTUnwrap(Bundle.module.url(forResource: name, withExtension: "json"))
    let object = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    return object["scenarios"] as? [[String: Any]] ?? []
  }

  private func text(_ any: Any) -> String {
    let data = try? JSONSerialization.data(withJSONObject: any, options: [.sortedKeys, .fragmentsAllowed])
    return data.map { String(decoding: $0, as: UTF8.self) } ?? "\(any)"
  }

  private func value<T: Decodable>(_ any: Any?) throws -> T {
    let data = try JSONSerialization.data(withJSONObject: [any ?? NSNull()])
    return try JSONDecoder().decode([T].self, from: data)[0]
  }
}
