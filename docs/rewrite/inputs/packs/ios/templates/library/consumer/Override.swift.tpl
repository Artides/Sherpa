{{header}}
import Foundation
import {{library.name}}

{{#each library.overrides}}
/// The consuming app's own {{Port}} (M17, G4's consumer check): the stub an app writes to replace a port of the library. It
/// hands each call to the module the library ships, and it passes the contract the library ships as a test kit.
public struct Consumer{{Port}}: {{Port}} {
  private let inner: any {{Port}}

  public init(files: URL) {
{{#if module}}
    inner = {{factory}}(environment: {{Port}}Environment(files: files, request: { _ in false }))
{{else}}
    inner = Default{{Port}}()
{{/if}}
  }
{{#each operations}}

  public func {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}) async throws({{Port}}Error) -> {{outputNative}} {
    try await inner.{{name}}({{#each input sep=", "}}{{name}}: {{name}}{{/each}})
  }
{{/each}}
}
{{/each}}
