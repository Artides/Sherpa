{{header}}
import Foundation
import Observation
{{#each requires}}
import {{Module}}
{{/each}}

/// The state holder of the screen {{id}}. {{description}}
@MainActor
@Observable
public final class {{Id}}Model: {{Id}}Modeling {
  public private(set) var phase: {{Id}}Phase = .{{viewState.initial}}
{{#each fields}}
  public private(set) var {{name}}: {{typeNative}}
{{/each}}
{{#each derived}}
  public var {{name}}: {{typeNative}} { fatalError("sherpa: not generated") }
{{/each}}

  public init({{#each params}}{{name}}: {{typeNative}}, {{/each}}{{#each ports}}{{as}}: any {{Port}}, {{/each}}navigate: @escaping @MainActor ({{ir.Module}}Route) async -> Void) {
    fatalError("sherpa: not generated")
  }

  public func isVisible(_ node: {{Id}}Node) -> Bool { fatalError("sherpa: not generated") }

  public func isEnabled(_ node: {{Id}}Node) -> Bool { fatalError("sherpa: not generated") }

  public func start() async { fatalError("sherpa: not generated") }

  public func send(_ event: {{Id}}Event) async { fatalError("sherpa: not generated") }
}
