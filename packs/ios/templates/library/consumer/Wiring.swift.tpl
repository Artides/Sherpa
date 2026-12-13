{{header}}
import Foundation
import SwiftUI
import {{library.name}}

/// The consuming app's wiring, as INTEGRATION.md says it: the library's one entry, with one port of its own.
@MainActor
public func makeConsumerRoot(files: URL) -> {{app.Module}}Root {
  make{{app.Module}}(
    SherpaEnvironment(files: files, request: { _ in false }),
    overrides: .init({{library.override.as}}: Consumer{{library.override.Port}}(files: files)))
}

/// The library on the consumer's screen.
public struct ConsumerRootView: View {
  private let root: {{app.Module}}Root

  public init(root: {{app.Module}}Root) {
    self.root = root
  }

  public var body: some View {
    {{app.Module}}RootView(root: root)
  }
}
