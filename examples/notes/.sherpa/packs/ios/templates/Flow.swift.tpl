{{header}}
import Observation
import SwiftUI
{{#each requires}}
import {{Module}}
{{/each}}

/// The screens that are open and the moves between them, as the navigation of the IR declares them.
@MainActor
@Observable
public final class {{ir.Module}}Flow {
  public enum Screen {
{{#each screens}}
    case {{camel}}({{Id}}Model)
{{/each}}

    /// The ID of the screen in the IR.
    public var id: String {
      switch self {
{{#each screens}}
      case .{{camel}}: return "{{id}}"
{{/each}}
      }
    }
  }

  /// The open screens, the first at the bottom.
  public private(set) var stack: [Screen] = []
{{#each ports}}
  private let {{as}}: any {{Port}}
{{/each}}

  public init({{#each ports sep=", "}}{{as}}: any {{Port}}{{/each}}) {
{{#each ports}}
    self.{{as}} = {{as}}
{{/each}}
  }
{{#each entries}}

  /// {{description}}
  public func start{{Id}}() async {
    await open{{screen}}()
  }
{{/each}}
{{#each screens}}

  /// Opens the screen {{id}} on top of the others.
  public func open{{Id}}({{#each params sep=", "}}{{name}}: {{typeNative}}{{/each}}{{#if hasParams}}, {{/if}}animation: Animation? = nil) async {
    let model = {{Id}}Model({{#each params}}{{name}}: {{name}}, {{/each}}{{#each @root.ports}}{{as}}: {{as}}, {{/each}}navigate: { [weak self] route in await self?.go(route) })
    withAnimation(animation) { stack.append(.{{camel}}(model)) }
    await model.start()
  }
{{/each}}

  /// Makes the move a screen asked for.
  public func go(_ route: {{ir.Module}}Route) async {
    switch route {
{{#each routes}}
{{#if isBack}}
    case .{{name}}:
      if !stack.isEmpty { stack.removeLast() }
{{#if arrive}}
      if case .{{toCamel}}(let model)? = stack.last { await model.send(.{{arrive}}) }
{{/if}}
{{else}}
    case .{{name}}{{#if hasParams}}({{#each params sep=", "}}let {{name}}{{/each}}){{/if}}:
      await open{{to}}({{#each params}}{{name}}: {{name}}, {{/each}}animation: {{#if motion}}MotionTokens.{{motion}}{{else}}nil{{/if}})
{{/if}}
{{/each}}
    }
  }
}

/// The feature on screen: a navigation stack over the flow.
public struct {{ir.Module}}FlowView: View {
  @State private var flow: {{ir.Module}}Flow

  public init(flow: {{ir.Module}}Flow) {
    _flow = State(initialValue: flow)
  }

  public var body: some View {
    // The stack moves only through the routes of the IR, so the path is read-only for the system.
    NavigationStack(path: Binding(get: { Array(flow.stack.indices.dropFirst()) }, set: { _ in })) {
      screen(at: 0)
        .navigationDestination(for: Int.self) { index in
          screen(at: index).navigationBarBackButtonHidden(true)
        }
    }
{{#each entries}}
{{#if @first}}
    .task { if flow.stack.isEmpty { await flow.start{{Id}}() } }
{{/if}}
{{/each}}
  }

  @ViewBuilder
  private func screen(at index: Int) -> some View {
    if index < flow.stack.count {
      switch flow.stack[index] {
{{#each screens}}
      case .{{camel}}(let model): {{Id}}View(model: model)
{{/each}}
      }
    }
  }
}
