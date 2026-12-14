{{header}}
import Foundation

/// The texts of the feature, by key. The texts themselves are in the string tables of each language.
public enum Strings {
{{#each strings.keys}}
  /// {{description}}
{{#if hasArgs}}
  public static func {{name}}({{#each args sep=", "}}{{id}}: String{{/each}}) -> String {
    String(format: NSLocalizedString("{{id}}", bundle: .module, comment: ""), {{#each args sep=", "}}{{id}}{{/each}})
  }
{{else}}
  public static var {{name}}: String { NSLocalizedString("{{id}}", bundle: .module, comment: "") }
{{/if}}
{{/each}}
}
