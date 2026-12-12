{{header}}
import Foundation
{{#each requires}}
import {{Module}}
{{/each}}

/// The default of the optional port {{ir.Port}}: where no module people own implements it, it answers
/// each operation with the default the IR declares and does nothing else. It holds the contract.
public struct Default{{ir.Port}}: {{ir.Port}} {
  public init() {}
{{#each operations}}

  /// {{description}} By default: {{#if failsByDefault}}fails with {{defaultFails}}{{else}}{{#if returnsValue}}the value the IR declares{{else}}nothing{{/if}}{{/if}}.
  public func {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}) async throws({{ir.Port}}Error) -> {{outputNative}} {
{{#if failsByDefault}}
    throw .{{defaultFailsCamel}}
{{else}}
{{#if returnsValue}}
    // swiftlint:disable:next force_try
    return try! JSONDecoder().decode([{{outputNative}}].self, from: Data("[{{defaultJson}}]".utf8))[0]
{{/if}}
{{/if}}
  }
{{/each}}
}
