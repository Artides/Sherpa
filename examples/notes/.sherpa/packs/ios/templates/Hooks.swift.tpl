{{header}}
import SwiftUI

/// Where a neutral hook is called: the hook, its screen, and the node or the moment it is attached to.
/// A hook gets nothing else: no model, no state, no way to send an event. It may change how something
/// looks or moves, never what the IR observes.
public struct {{ir.Module}}HookContext: Sendable {
  public let hook: String
  public let screen: String
  public let node: String?
  public let moment: String?

  public init(hook: String, screen: String, node: String?, moment: String?) {
    self.hook = hook
    self.screen = screen
    self.node = node
    self.moment = moment
  }
}

/// The body of a neutral hook.
public typealias {{ir.Module}}Hook = @MainActor @Sendable ({{ir.Module}}HookContext) -> Void

/// The neutral hooks of {{ir.id}}. Each does nothing until the host installs a body people wrote
/// under native/ios/hooks/{{ir.Module}}/.
@MainActor
public enum {{ir.Module}}Hooks {
{{#each hooks}}
  /// {{description}} Attached to {{#if onNode}}the node {{node}}{{else}}{{on}}{{/if}} of {{screen}}.
  public static var {{name}}: {{ir.Module}}Hook = { _ in }

{{/each}}
}

extension View {
  /// Calls a neutral hook of a node when the node appears, with its context.
  public func sherpaHook(_ hook: @escaping {{ir.Module}}Hook, _ context: {{ir.Module}}HookContext) -> some View {
    onAppear { hook(context) }
  }
}
