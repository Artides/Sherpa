{{header}}
// The library's one wiring entry (M17): an app that uses {{library.name}} imports it and calls make{{app.Module}}, and nothing
// else of the library is part of its contract (api.json). The modules of the surface are re-exported from here.
{{#each library.exposedModules}}
@_exported import {{Module}}
{{/each}}
{{#each library.owned}}
@_exported import {{moduleName}}
{{/each}}
import Foundation

/// What the consuming app gives the library: where its modules keep their files, and how they ask the person for a capability.
public struct SherpaEnvironment: Sendable {
  public let files: URL
  public let request: @Sendable (String) async -> Bool

  public init(files: URL, request: @escaping @Sendable (String) async -> Bool) {
    self.files = files
    self.request = request
  }
}

/// The ports a consuming app may implement itself. Each one it leaves out is made by the module the library ships; an
/// implementation of its own passes the port's contract, which the library ships as {Port}Contract.
public struct {{app.Module}}Overrides: Sendable {
{{#each library.ports}}
  public var {{as}}: (any {{Port}})?
{{/each}}

  public init({{#each library.ports sep=", "}}{{as}}: (any {{Port}})? = nil{{/each}}) {
{{#each library.ports}}
    self.{{as}} = {{as}}
{{/each}}
  }
}

/// The library: every port made by its module, or by the consuming app where it overrides one, handed to the composition root.
@MainActor
public func make{{app.Module}}(_ environment: SherpaEnvironment, overrides: {{app.Module}}Overrides = .init()) -> {{app.Module}}Root {
  {{app.Module}}Root(
{{#each library.ports}}
{{#if module}}
    {{as}}: overrides.{{as}} ?? {{factory}}(environment: {{Port}}Environment(files: environment.files, request: environment.request)){{#unless @last}},{{/unless}}
{{else}}
    {{as}}: overrides.{{as}} ?? Default{{Port}}(){{#unless @last}},{{/unless}}
{{/if}}
{{/each}}
  )
}
