{{header}}
import Foundation
{{#each requires}}
import {{Module}}
{{/each}}

/// {{description}}
/// A module that people own implements it. This file is generated: change the port IR instead.
public protocol {{ir.Port}}: Sendable {
{{#each operations}}
  /// {{description}}
  func {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}) async throws({{ir.Port}}Error) -> {{outputNative}}
{{/each}}
}

/// The errors of {{ir.Port}}. An operation throws nothing else: the compiler holds every implementation to it.
public enum {{ir.Port}}Error: String, Error, Codable, Sendable, CaseIterable {
{{#each errors}}
  /// {{description}}
  case {{name}} = "{{id}}"
{{/each}}
}
