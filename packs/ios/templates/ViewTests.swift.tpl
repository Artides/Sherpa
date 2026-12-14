{{header}}
import SwiftUI
import UIKit
import XCTest
import Darwin
{{#each requires}}
import {{Module}}
{{/each}}
@testable import {{ir.Module}}

/// The view tests of {{ir.id}}. Each scenario is replayed as its scenario test replays it; after every step
/// the view of the screen on top is rendered in a window and its accessibility tree is read: the elements
/// with the ID of a node, in reading order, with what assistive technology says and whether they are enabled.
/// The tree is printed for the engine, which compares it with the tree it computed from the IR (views.json).
/// They run hosted in the app (0109): SwiftUI builds accessibility elements only in an app, with automation on.
final class ViewTests: XCTestCase {
  /// Assistive technology's automation mode, so that SwiftUI builds the accessibility elements of its views. A private
  /// API, named only here, in the test host: never in the app target or a release build (0109, project/private-api).
  override class func setUp() {
    super.setUp()
    guard let handle = dlopen("/usr/lib/libAccessibility.dylib", RTLD_NOW), let symbol = dlsym(handle, "_AXSSetAutomationEnabled") else { return }
    typealias Enable = @convention(c) (Bool) -> Void
    unsafeBitCast(symbol, to: Enable.self)(true)
  }

{{#each scenarios}}
  /// {{title}}
  @MainActor func test_view_{{id}}() async throws { try await run("{{id}}") }

{{/each}}
  @MainActor
  private func run(_ scenario: String) async throws {
    let suite = "{{ir.id}}"
    let records = try XCTUnwrap(try resource("vectors").first { $0["id"] as? String == scenario }?["records"] as? [[String: Any]])
    let expected = try XCTUnwrap(try resource("views").first { $0["id"] as? String == scenario }?["steps"] as? [[String: Any]])
    // Only the nodes of the IR: UIKit gives its own bars identifiers (the title, "Toolbar") that are no node.
    let trees = try resource("views").flatMap { ($0["steps"] as? [[String: Any]] ?? []).map { $0["tree"] as? [[String: Any]] ?? [] } }
    let nodes = Set(trees.flatMap { $0.compactMap { $0["id"] as? String } })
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
      let tree = await read(view, want).filter { nodes.contains($0["id"] as? String ?? "") }
      print("SHERPA-VIEW " + text(["suite": suite, "scenario": scenario, "step": step, "tree": tree]))
      // The engine compares the tree with the IR's at G3 and names the rule (0100); the test only observes.
    }
  }

  /// The accessibility tree of a view: the elements whose identifier is a node of the IR, in reading order.
  /// The k-th element of a node under a list is given the k-th item key the IR expects for that node.
  /// The screen is in a NavigationStack, as the app shows it, so that its toolbar is rendered; its window is on the app's scene.
  @MainActor
  private func read(_ view: AnyView, _ want: [[String: Any]]) async -> [[String: Any]] {
    let host = UIHostingController(rootView: NavigationStack { view })
    let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
    let window = scene.map { UIWindow(windowScene: $0) } ?? UIWindow()
    window.frame = CGRect(x: 0, y: 0, width: 430, height: 932)
    window.rootViewController = host
    window.makeKeyAndVisible()
    host.view.layoutIfNeeded()
    // SwiftUI builds the elements after the layout, on the run loop.
    try? await Task.sleep(for: .milliseconds(150))
    var found: [[String: Any]] = []
    var seen = Set<ObjectIdentifier>()
    func walk(_ element: NSObject) {
      guard seen.insert(ObjectIdentifier(element)).inserted else { return }
      // SwiftUI's elements answer accessibilityIdentifier without conforming to UIAccessibilityIdentification.
      let id = element.responds(to: NSSelectorFromString("accessibilityIdentifier")) ? (element.value(forKey: "accessibilityIdentifier") as? String ?? "") : ""
      if !id.isEmpty {
        found.append([
          "id": id, "label": label(element),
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

  /// What assistive technology says an element is: its label; a text field with none is read by its placeholder, the
  /// title SwiftUI gives it, and never by the text typed into it.
  private func label(_ element: NSObject) -> String {
    if let label = element.accessibilityLabel, !label.isEmpty { return label }
    let placeholder = NSSelectorFromString("accessibilityPlaceholderValue")
    guard element.responds(to: placeholder) else { return "" }
    return element.value(forKey: "accessibilityPlaceholderValue") as? String ?? ""
  }

  /// The data beside the tests, in the test bundle.
  private func resource(_ name: String) throws -> [[String: Any]] {
    let url = try XCTUnwrap(Bundle(for: ViewTests.self).url(forResource: name, withExtension: "json"))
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
