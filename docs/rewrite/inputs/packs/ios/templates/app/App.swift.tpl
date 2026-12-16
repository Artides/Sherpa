{{header}}
import {{app.Module}}
{{#each app.ports}}
import {{Module}}
{{/each}}
{{#each app.owned}}
import {{moduleName}}
{{/each}}
import SwiftUI

/// What the app gives the modules people own: where they keep files, and how they ask the person for a capability.
public struct SherpaEnvironment: Sendable {
  public let files: URL
  public let request: @Sendable (String) async -> Bool

  public init(files: URL, request: @escaping @Sendable (String) async -> Bool) {
    self.files = files
    self.request = request
  }

  /// The app's Application Support folder. A capability is asked for by the module that needs it.
  public static let live = SherpaEnvironment(files: URL.applicationSupportDirectory, request: { _ in false })
}

/// The app: every module people own, made by its factory, handed to the composition root.
@MainActor
public func make{{app.Module}}(_ environment: SherpaEnvironment) -> {{app.Module}}Root {
  {{app.Module}}Root(
{{#each app.ports}}
{{#if module}}
    {{as}}: {{factory}}(environment: {{Port}}Environment(files: environment.files, request: environment.request)){{#unless @last}},{{/unless}}
{{else}}
    {{as}}: Default{{Port}}(){{#unless @last}},{{/unless}}
{{/if}}
{{/each}}
  )
}

@main
struct {{app.Product}}Main: App {
  private let root = make{{app.Module}}(.live)

  var body: some Scene {
    WindowGroup {
      {{app.Module}}RootView(root: root)
    }
  }
}
