// sherpa: generated lend.loans/hooks from lend.loans@0.1.0 key d8c92f6b3e53 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect

/**
 * Where a neutral hook is called: the hook, its screen, and the node or moment it is attached to.
 * A hook gets nothing else: no state holder and no way to send an event. It may change how
 * something looks or moves, never what the IR observes.
 */
public data class LendLoansHookContext(
    public val hook: String,
    public val screen: String,
    public val node: String?,
    public val moment: String?,
)

/** The body of a neutral hook. */
public typealias LendLoansHook = (context: LendLoansHookContext) -> Unit

/**
 * The neutral hooks of lend.loans. Each does nothing until the host installs a body people
 * wrote under native/android/hooks/lend-loans/.
 */
public object LendLoansHooks {
    /** The due badge is drawn in each platform's own style. (visual; at node dueBadge of LoanList) */
    public var dueBadgeStyle: LendLoansHook = {}
}

/** Calls a neutral hook of a node when the node first appears. */
@Composable
public fun LendLoansHookEffect(hook: LendLoansHook, context: LendLoansHookContext) {
    LaunchedEffect(context) { hook(context) }
}
