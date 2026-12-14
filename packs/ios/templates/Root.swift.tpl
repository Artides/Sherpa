{{header}}
import SwiftUI
{{#each requires}}
import {{Module}}
{{/each}}

/// {{description}}
/// The composition root: it hands every feature the ports the composition IR wires to it.
/// Whoever hosts the app creates the modules people own and gives them here.
@MainActor
public final class {{ir.Module}}Root {
{{#each wiredPorts}}
  private let {{as}}: any {{Port}}
{{/each}}

  public init({{#each wiredPorts sep=", "}}{{as}}: any {{Port}}{{/each}}) {
{{#each wiredPorts}}
    self.{{as}} = {{as}}
{{/each}}
  }
{{#each features}}

  /// {{description}}
  public func make{{Alias}}Flow() -> {{Module}}Flow {
    {{Module}}Flow({{#each ports sep=", "}}{{as}}: {{wired}}{{/each}})
  }
{{/each}}
}

/// The app on screen: it starts where the composition IR says.
public struct {{ir.Module}}RootView: View {
  @State private var flow: {{start.Module}}Flow

  public init(root: {{ir.Module}}Root) {
    _flow = State(initialValue: root.make{{start.Alias}}Flow())
  }

  public var body: some View {
    {{start.Module}}FlowView(flow: flow)
  }
}
