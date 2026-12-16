{% set name = file.id | pascal %}
import SwiftUI

/// Where a neutral hook is called: the hook, its screen, and the node or moment it is attached to.
/// A hook gets nothing else: no state holder and no way to send an event. It may change how
/// something looks or moves, never what the IR observes.
public struct {{ name }}HookContext: Sendable {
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
public typealias {{ name }}Hook = @MainActor @Sendable ({{ name }}HookContext) -> Void

/// The neutral hooks of {{ file.id }}. Each does nothing until the host installs a body people
/// wrote under native/{{ pack.target }}/hooks/{{ name }}/.
@MainActor
public enum {{ name }}Hooks {
{% for h in file.data.hooks | default([]) %}
  /// {{ h.description | default(h.id) }} ({{ h.purpose }}; at {% if h.at.node is defined %}node {{ h.at.node.node }} of {{ h.at.node.screen }}{% else %}{{ h.at | items | first | first }}{% endif %})
  public static var {{ h.id | escape }}: {{ name }}Hook = { _ in }
{% endfor %}
}

extension View {
  /// Calls a neutral hook of a node when the node appears.
  public func sherpaHook(_ hook: @escaping {{ name }}Hook, _ context: {{ name }}HookContext) -> some View {
    onAppear { hook(context) }
  }
}
