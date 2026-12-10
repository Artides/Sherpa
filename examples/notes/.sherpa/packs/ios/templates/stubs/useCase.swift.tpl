{{header}}
import Foundation
{{#each requires}}
import {{Module}}
{{/each}}

/// {{description}}
public struct {{Id}}: Sendable {
{{#each ports}}
  private let {{as}}: any {{Port}}
{{/each}}

  public init({{#each ports sep=", "}}{{as}}: any {{Port}}{{/each}}) {
{{#each ports}}
    self.{{as}} = {{as}}
{{/each}}
  }

  public func callAsFunction({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}) async throws({{ir.Module}}Error) -> {{outputNative}} {
    fatalError("sherpa: not generated")
  }
}
