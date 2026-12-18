// Generated lend.loans/contracts from lend.loans@0.1.0 key 00155bc132d1 by android@1.0.0. Do not edit.
package lend.loans

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** Where lend.loans can go. A screen asks for a route; the flow makes the move. */
public sealed interface LendLoansRoute {
    /** Pushes the loan's detail over the list. */
    public data class OpenLoan(public val loan: lend.domain.Loan) : LendLoansRoute

    /** Presents the lend form over the list. */
    public data object OpenNew : LendLoansRoute

    /** Closes the detail; the list reloads. */
    public data object BackToList : LendLoansRoute

    /** Closes the form; the list reloads. */
    public data object CloseNew : LendLoansRoute

    /** Leaves the feature through its exit openFriends. */
    public data object OpenFriends : LendLoansRoute
}

/** How lend.loans can be left, for the app to wire. */
public sealed interface LendLoansExit {
    /** Hands over to the friends feature. */
    public data object OpenFriends : LendLoansExit
}

// LoanList

/** The states of the screen LoanList. [id] is the state's ID in the IR. */
public enum class LoanListPhase(public val id: String) {
    /** The loans are being read. */
    Loading("loading"),
    /** The loans are shown. */
    Ready("ready"),
    /** The loans could not be read. */
    Failed("failed"),
}

/** The events of the screen LoanList. */
public sealed interface LoanListEvent {
    /** The loans were read. */
    public data class Loaded(public val result: List<lend.domain.Loan>) : LoanListEvent

    /** The loans could not be read. */
    public data class LoadFailed(public val error: String) : LoanListEvent

    /** The list is shown again after another screen closed. */
    public data object Refreshed : LoanListEvent

    /** The user opens a loan. */
    public data class OpenTapped(public val loan: lend.domain.Loan) : LoanListEvent

    /** The user starts a new loan. */
    public data object NewTapped : LoanListEvent

    /** The user tries the load again. */
    public data object RetryTapped : LoanListEvent

    /** The user opens the friends. */
    public data object FriendsTapped : LoanListEvent

    public companion object {
        /**
         * The event a scenario names, with its arguments decoded; null for a name the screen
         * does not have or arguments that are not of its types.
         */
        public fun decoded(name: String, with: JsonElement): LoanListEvent? {
            return when (name) {
                "loaded" ->
                    Loaded(
                        result = Wire.decode<List<lend.domain.Loan>>(with.at("result")) { return null },
                    )
                "loadFailed" ->
                    LoadFailed(
                        error = Wire.decode<String>(with.at("error")) { return null },
                    )
                "refreshed" -> Refreshed
                "openTapped" ->
                    OpenTapped(
                        loan = Wire.decode<lend.domain.Loan>(with.at("loan")) { return null },
                    )
                "newTapped" -> NewTapped
                "retryTapped" -> RetryTapped
                "friendsTapped" -> FriendsTapped
                else -> null
            }
        }
    }
}

/** The nodes of the view of LoanList, in document order. [id] is the node's test tag. */
public enum class LoanListNode(public val id: String) {
    /** The progress busy. */
    Busy("busy"),
    /** The message loadError. */
    LoadError("loadError"),
    /** The action retryButton. */
    RetryButton("retryButton"),
    /** The message noLoans. */
    NoLoans("noLoans"),
    /** The list loanRows. */
    LoanRows("loanRows"),
    /** The text loanRow. */
    LoanRow("loanRow"),
    /** The text dueBadge. */
    DueBadge("dueBadge"),
    /** The action openLoanButton. */
    OpenLoanButton("openLoanButton"),
    /** The action newLoanButton. */
    NewLoanButton("newLoanButton"),
    /** The action friendsButton. */
    FriendsButton("friendsButton"),
}

/** What the state holder of LoanList gives its view and its tests. */
public interface LoanListModeling {
    /** The state the screen is in. */
    public val phase: LoanListPhase

    /** The open loans shown. */
    public val loans: List<Loan>

    /** The error of the last load, if any. */
    public val failure: String

    /** Whether [node] is shown. */
    public fun isVisible(node: LoanListNode): Boolean

    /** Whether [node] can be used. */
    public fun isEnabled(node: LoanListNode): Boolean

    /** Enters the initial state and runs what it runs on entry, to the end. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: LoanListEvent)

    /** What a test observes of the screen, in the vectors' terms. */
    public fun testObserved(): Map<String, JsonElement> =
        mapOf(
            "state" to JsonPrimitive(phase.id),
            "fields" to
                JsonObject(
                    mapOf(
                        "loans" to Wire.json(loans),
                        "failure" to Wire.json(failure),
                    ),
                ),
            "derived" to JsonObject(emptyMap()),
            "visible" to
                JsonObject(
                    LoanListNode.entries.filter(::isVisible).associate { it.id to JsonPrimitive(isEnabled(it)) },
                ),
        )
}

// LoanDetail

/** The states of the screen LoanDetail. [id] is the state's ID in the IR. */
public enum class LoanDetailPhase(public val id: String) {
    /** The loan is shown. */
    Viewing("viewing"),
    /** The change is being stored; while it's saving, both buttons are off. */
    Saving("saving"),
    /** The change ended in a way the user must read before closing. */
    Settled("settled"),
    /** The screen is closed. */
    Closed("closed"),
}

/** The events of the screen LoanDetail. */
public sealed interface LoanDetailEvent {
    /** The user marks the loan returned. */
    public data object ReturnTapped : LoanDetailEvent

    /** The user marks the loan lost. */
    public data object LostTapped : LoanDetailEvent

    /** The change was stored. */
    public data class Done(public val result: lend.domain.Loan) : LoanDetailEvent

    /** The change ended with an error. */
    public data class ChangeFailed(public val error: String) : LoanDetailEvent

    /** The user closes the screen. */
    public data object CloseTapped : LoanDetailEvent

    public companion object {
        /**
         * The event a scenario names, with its arguments decoded; null for a name the screen
         * does not have or arguments that are not of its types.
         */
        public fun decoded(name: String, with: JsonElement): LoanDetailEvent? {
            return when (name) {
                "returnTapped" -> ReturnTapped
                "lostTapped" -> LostTapped
                "done" ->
                    Done(
                        result = Wire.decode<lend.domain.Loan>(with.at("result")) { return null },
                    )
                "changeFailed" ->
                    ChangeFailed(
                        error = Wire.decode<String>(with.at("error")) { return null },
                    )
                "closeTapped" -> CloseTapped
                else -> null
            }
        }
    }
}

/** The nodes of the view of LoanDetail, in document order. [id] is the node's test tag. */
public enum class LoanDetailNode(public val id: String) {
    /** The text thingText. */
    ThingText("thingText"),
    /** The text friendText. */
    FriendText("friendText"),
    /** The text lentText. */
    LentText("lentText"),
    /** The text dueText. */
    DueText("dueText"),
    /** The text statusText. */
    StatusText("statusText"),
    /** The text noteText. */
    NoteText("noteText"),
    /** The action returnButton. */
    ReturnButton("returnButton"),
    /** The action lostButton. */
    LostButton("lostButton"),
    /** The progress savingBusy. */
    SavingBusy("savingBusy"),
    /** The message saveError. */
    SaveError("saveError"),
    /** The message closedNote. */
    ClosedNote("closedNote"),
    /** The message uncertainNote. */
    UncertainNote("uncertainNote"),
    /** The message reminderNote. */
    ReminderNote("reminderNote"),
    /** The action closeDetail. */
    CloseDetail("closeDetail"),
}

/** What the state holder of LoanDetail gives its view and its tests. */
public interface LoanDetailModeling {
    /** The state the screen is in. */
    public val phase: LoanDetailPhase

    /** The loan as last saved. */
    public val current: Loan

    /** The error of the last action, if any. */
    public val failure: String

    /** Whether [node] is shown. */
    public fun isVisible(node: LoanDetailNode): Boolean

    /** Whether [node] can be used. */
    public fun isEnabled(node: LoanDetailNode): Boolean

    /** Enters the initial state and runs what it runs on entry, to the end. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: LoanDetailEvent)

    /** What a test observes of the screen, in the vectors' terms. */
    public fun testObserved(): Map<String, JsonElement> =
        mapOf(
            "state" to JsonPrimitive(phase.id),
            "fields" to
                JsonObject(
                    mapOf(
                        "current" to Wire.json(current),
                        "failure" to Wire.json(failure),
                    ),
                ),
            "derived" to JsonObject(emptyMap()),
            "visible" to
                JsonObject(
                    LoanDetailNode.entries.filter(::isVisible).associate { it.id to JsonPrimitive(isEnabled(it)) },
                ),
        )
}

// AddLoan

/** The states of the screen AddLoan. [id] is the state's ID in the IR. */
public enum class AddLoanPhase(public val id: String) {
    /** The friends are being read. */
    Loading("loading"),
    /** The user fills the form. */
    Editing("editing"),
    /** The loan is being stored. */
    Saving("saving"),
    /** The save ended in a way the user must read before closing. */
    Settled("settled"),
    /** The form is closed. */
    Closed("closed"),
}

/** The events of the screen AddLoan. */
public sealed interface AddLoanEvent {
    /** The friends were read. */
    public data class FriendsLoaded(public val result: List<lend.domain.Friend>) : AddLoanEvent

    /** The friends could not be read. */
    public data class FriendsFailed(public val error: String) : AddLoanEvent

    /** The user types what is lent. */
    public data class ThingChanged(public val value: String) : AddLoanEvent

    /** The user picks a friend. */
    public data class FriendPicked(public val picked: lend.domain.Friend) : AddLoanEvent

    /** The due date moves a week earlier. */
    public data object SoonerTapped : AddLoanEvent

    /** The due date moves a week later. */
    public data object LaterTapped : AddLoanEvent

    /** The user saves the loan. */
    public data object SaveTapped : AddLoanEvent

    /** The loan was stored. */
    public data class Saved(public val result: lend.domain.Loan) : AddLoanEvent

    /** The save ended with an error. */
    public data class SaveFailed(public val error: String) : AddLoanEvent

    /** The user closes the form. */
    public data object CloseTapped : AddLoanEvent

    public companion object {
        /**
         * The event a scenario names, with its arguments decoded; null for a name the screen
         * does not have or arguments that are not of its types.
         */
        public fun decoded(name: String, with: JsonElement): AddLoanEvent? {
            return when (name) {
                "friendsLoaded" ->
                    FriendsLoaded(
                        result = Wire.decode<List<lend.domain.Friend>>(with.at("result")) { return null },
                    )
                "friendsFailed" ->
                    FriendsFailed(
                        error = Wire.decode<String>(with.at("error")) { return null },
                    )
                "thingChanged" ->
                    ThingChanged(
                        value = Wire.decode<String>(with.at("value")) { return null },
                    )
                "friendPicked" ->
                    FriendPicked(
                        picked = Wire.decode<lend.domain.Friend>(with.at("picked")) { return null },
                    )
                "soonerTapped" -> SoonerTapped
                "laterTapped" -> LaterTapped
                "saveTapped" -> SaveTapped
                "saved" ->
                    Saved(
                        result = Wire.decode<lend.domain.Loan>(with.at("result")) { return null },
                    )
                "saveFailed" ->
                    SaveFailed(
                        error = Wire.decode<String>(with.at("error")) { return null },
                    )
                "closeTapped" -> CloseTapped
                else -> null
            }
        }
    }
}

/** The nodes of the view of AddLoan, in document order. [id] is the node's test tag. */
public enum class AddLoanNode(public val id: String) {
    /** The progress friendsBusy. */
    FriendsBusy("friendsBusy"),
    /** The message addFriendFirst. */
    AddFriendFirst("addFriendFirst"),
    /** The input thingInput. */
    ThingInput("thingInput"),
    /** The list friendRows. */
    FriendRows("friendRows"),
    /** The action pickFriend. */
    PickFriend("pickFriend"),
    /** The text chosenText. */
    ChosenText("chosenText"),
    /** The text dueText. */
    DueText("dueText"),
    /** The action soonerButton. */
    SoonerButton("soonerButton"),
    /** The action laterButton. */
    LaterButton("laterButton"),
    /** The action saveLoan. */
    SaveLoan("saveLoan"),
    /** The progress savingBusy. */
    SavingBusy("savingBusy"),
    /** The message saveError. */
    SaveError("saveError"),
    /** The message uncertainNote. */
    UncertainNote("uncertainNote"),
    /** The message reminderNote. */
    ReminderNote("reminderNote"),
    /** The message friendsError. */
    FriendsError("friendsError"),
    /** The action closeForm. */
    CloseForm("closeForm"),
}

/** What the state holder of AddLoan gives its view and its tests. */
public interface AddLoanModeling {
    /** The state the screen is in. */
    public val phase: AddLoanPhase

    /** The saved friends to choose from. */
    public val friends: List<Friend>

    /** What is lent, as typed. */
    public val thing: String

    /** The friend chosen; empty ID until one is chosen. */
    public val friend: Friend

    /** Two weeks unless changed. */
    public val dueDays: Long

    /** The error of the last save, if any. */
    public val failure: String

    /** A thing is named and a friend chosen. */
    public val canSave: Boolean

    /** Whether [node] is shown. */
    public fun isVisible(node: AddLoanNode): Boolean

    /** Whether [node] can be used. */
    public fun isEnabled(node: AddLoanNode): Boolean

    /** Enters the initial state and runs what it runs on entry, to the end. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: AddLoanEvent)

    /** What a test observes of the screen, in the vectors' terms. */
    public fun testObserved(): Map<String, JsonElement> =
        mapOf(
            "state" to JsonPrimitive(phase.id),
            "fields" to
                JsonObject(
                    mapOf(
                        "friends" to Wire.json(friends),
                        "thing" to Wire.json(thing),
                        "friend" to Wire.json(friend),
                        "dueDays" to Wire.json(dueDays),
                        "failure" to Wire.json(failure),
                    ),
                ),
            "derived" to
                JsonObject(
                    mapOf(
                        "canSave" to Wire.json(canSave),
                    ),
                ),
            "visible" to
                JsonObject(
                    AddLoanNode.entries.filter(::isVisible).associate { it.id to JsonPrimitive(isEnabled(it)) },
                ),
        )
}
