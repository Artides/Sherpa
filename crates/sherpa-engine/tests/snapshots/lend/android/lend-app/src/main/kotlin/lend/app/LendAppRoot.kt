// sherpa: generated lend.app/root from lend.app@0.1.0 key 413bf5585e20 by android@1.0.0. Do not edit.
package lend.app

import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateListOf
import lend.clock.*
import lend.contacts.*
import lend.friends.*
import lend.loanstore.*
import lend.loans.*
import lend.reminders.*
import sherpa.runtime.*

/**
 * The app Lend: its features, opened from its entry and from each other's exits,
 * over the ports it wires. A port the app holds for its life is given once; a port each
 * feature gets its own of is given as a function that makes one.
 */
public class LendAppRoot(
    private val clock: LendClockPort,
    private val contacts: () -> LendContactsPort,
    private val reminders: LendRemindersPort,
    private val store: LendLoanStorePort,
) {
    /** An open feature. */
    public sealed interface Feature {
        /** The feature loans. */
        public class Loans(public val flow: LendLoansFlow) : Feature

        /** The feature friends. */
        public class Friends(public val flow: LendFriendsFlow) : Feature
    }

    private val opened = mutableStateListOf<Feature>()

    /** The open features, the first at the bottom. */
    public val features: List<Feature> get() = opened

    /** Opens the app at its entry. */
    public suspend fun start() {
        loans(entry = "main")
    }

    /** Leaves the feature on top, back to the one below it. */
    public fun back() {
        if (opened.size > 1) opened.removeLastOrNull()
    }

    /** A new flow of loans, on top of the open features, not yet started. */
    public fun attachLoans(): LendLoansFlow {
        val flow =
            LendLoansFlow(
                store = store,
                reminders = reminders,
                clock = clock,
                onExit = ::leaveLoans,
            )
        opened.add(Feature.Loans(flow))
        return flow
    }

    /** Opens loans at its entry [entry]. */
    public suspend fun loans(entry: String) {
        attachLoans().enter(entry)
    }

    private suspend fun leaveLoans(exit: LendLoansExit) {
        if (exit is LendLoansExit.OpenFriends) {
            friends(entry = "main")
        }
    }

    /** A new flow of friends, on top of the open features, not yet started. */
    public fun attachFriends(): LendFriendsFlow {
        val flow =
            LendFriendsFlow(
                store = store,
                contacts = contacts(),
                onExit = ::leaveFriends,
            )
        opened.add(Feature.Friends(flow))
        return flow
    }

    /** Opens friends at its entry [entry]. */
    public suspend fun friends(entry: String) {
        attachFriends().enter(entry)
    }

    /** The app wires no exit of friends. */
    @Suppress("UNUSED_PARAMETER")
    private fun leaveFriends(exit: LendFriendsExit): Unit = Unit

    public companion object {
        /**
         * The root over the implementations people wrote, each made by its module's factory in its
         * port's package and held to the time limits of its IR.
         */
        public fun live(environment: SherpaEnvironment): LendAppRoot =
            LendAppRoot(
                clock = TimedLendClockPort(makeLendClock(environment)),
                contacts = { TimedLendContactsPort(makeLendContacts(environment)) },
                reminders = TimedLendRemindersPort(makeLendReminders(environment)),
                store = TimedLendLoanStorePort(makeLendLoanStore(environment)),
            )
    }
}

/** Lend on screen: the feature on top. */
@Composable
public fun LendAppRootView(root: LendAppRoot) {
    LaunchedEffect(root) { if (root.features.isEmpty()) root.start() }
    when (val top = root.features.lastOrNull()) {
        is LendAppRoot.Feature.Loans -> LendLoansFlowView(top.flow) {}
        is LendAppRoot.Feature.Friends -> LendFriendsFlowView(top.flow) {}
        null -> CircularProgressIndicator()
    }
}
