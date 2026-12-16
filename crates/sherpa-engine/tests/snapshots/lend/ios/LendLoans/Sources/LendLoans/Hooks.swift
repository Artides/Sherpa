// sherpa: generated lend.loans/hooks from lend.loans@0.1.0 key 3d462105d589 by ios@1.0.0. Do not edit.
import SwiftUI

/// Where a neutral hook is called: the hook, its screen, and the node or moment it is attached to.
/// A hook gets nothing else: no state holder and no way to send an event. It may change how
/// something looks or moves, never what the IR observes.
public struct LendLoansHookContext: Sendable {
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
public typealias LendLoansHook = @MainActor @Sendable (LendLoansHookContext) -> Void

/// The neutral hooks of lend.loans. Each does nothing until the host installs a body people
/// wrote under native/ios/hooks/LendLoans/.
@MainActor
public enum LendLoansHooks {
  /// The due badge is drawn in each platform's own style. (visual; at node dueBadge of LoanList)
  public static var dueBadgeStyle: LendLoansHook = { _ in }
}

extension View {
  /// Calls a neutral hook of a node when the node appears.
  public func sherpaHook(_ hook: @escaping LendLoansHook, _ context: LendLoansHookContext) -> some View {
    onAppear { hook(context) }
  }
}
