{{header}}
/// The errors of the feature. A use case throws nothing else.
public enum {{ir.Module}}Error: String, Error, Codable, Sendable, CaseIterable {
{{#each errors}}
  /// {{description}}
  case {{name}} = "{{id}}"
{{/each}}
}
