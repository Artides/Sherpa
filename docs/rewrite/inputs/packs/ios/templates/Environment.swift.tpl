{{header}}
import Foundation

/// What the app gives the module that implements {{ir.Port}}: a folder of its own, and a way to ask the person for a
/// capability the port declares, by its neutral name. The module exports `make{{ir.Port}}(environment:)`, the one way
/// the generated app makes it.
public struct {{ir.Port}}Environment: Sendable {
  /// A folder of the app's own files that the module may keep its data in.
  public let files: URL
  /// Asks the person for a capability the port declares; true when it is granted.
  public let request: @Sendable (String) async -> Bool

  public init(files: URL, request: @escaping @Sendable (String) async -> Bool) {
    self.files = files
    self.request = request
  }
}
