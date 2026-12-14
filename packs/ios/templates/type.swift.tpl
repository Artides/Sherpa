{{header}}
{{#if isEnum}}
{{#if description}}
/// {{description}}
{{/if}}
public enum {{Id}}: String, Codable, Sendable, CaseIterable {
{{#each values}}
  /// {{description}}
  case {{name}}
{{/each}}
}
{{else}}
{{#if description}}
/// {{description}}
{{/if}}
public struct {{Id}}: {{#if isError}}Error, {{/if}}Codable, Sendable, Equatable {
{{#each fields}}
  /// {{description}}
  public var {{name}}: {{typeNative}}
{{/each}}

  public init({{#each fields sep=", "}}{{name}}: {{typeNative}}{{/each}}) {
{{#each fields}}
    self.{{name}} = {{name}}
{{/each}}
  }
}
{{/if}}
