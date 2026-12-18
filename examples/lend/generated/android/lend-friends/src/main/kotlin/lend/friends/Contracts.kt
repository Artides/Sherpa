// Generated lend.friends/contracts from lend.friends@0.1.0 key 35ea7527d8a0 by android@1.0.0. Do not edit.
package lend.friends

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import app.runtime.*

/** Where lend.friends can go. A screen asks for a route; the flow makes the move. */
public sealed interface LendFriendsRoute {
    /** Pushes the add screen over the list. */
    public data object OpenAdd : LendFriendsRoute

    /** Closes the add screen; the list reloads. */
    public data object CloseAdd : LendFriendsRoute
}

/** How lend.friends can be left, for the app to wire: it has no exit. */
public sealed interface LendFriendsExit

// FriendList

/** The states of the screen FriendList. [id] is the state's ID in the IR. */
public enum class FriendListPhase(public val id: String) {
    /** The friends are being read. */
    Loading("loading"),
    /** The friends are shown. */
    Ready("ready"),
    /** The friends could not be read. */
    Failed("failed"),
}

/** The events of the screen FriendList. */
public sealed interface FriendListEvent {
    /** The friends were read. */
    public data class Loaded(public val result: List<lend.domain.Friend>) : FriendListEvent

    /** The friends could not be read. */
    public data class LoadFailed(public val error: String) : FriendListEvent

    /** The user adds a friend. */
    public data object AddTapped : FriendListEvent

    /** The list is shown again after the add screen closed. */
    public data object Refreshed : FriendListEvent

    /** The user tries the load again. */
    public data object RetryTapped : FriendListEvent

    public companion object {
        /**
         * The event a scenario names, with its arguments decoded; null for a name the screen
         * does not have or arguments that are not of its types.
         */
        public fun decoded(name: String, with: JsonElement): FriendListEvent? {
            return when (name) {
                "loaded" ->
                    Loaded(
                        result = Wire.decode<List<lend.domain.Friend>>(with.at("result")) { return null },
                    )
                "loadFailed" ->
                    LoadFailed(
                        error = Wire.decode<String>(with.at("error")) { return null },
                    )
                "addTapped" -> AddTapped
                "refreshed" -> Refreshed
                "retryTapped" -> RetryTapped
                else -> null
            }
        }
    }
}

/** The nodes of the view of FriendList, in document order. [id] is the node's test tag. */
public enum class FriendListNode(public val id: String) {
    /** The progress busy. */
    Busy("busy"),
    /** The message loadError. */
    LoadError("loadError"),
    /** The action retryButton. */
    RetryButton("retryButton"),
    /** The list friendRows. */
    FriendRows("friendRows"),
    /** The text friendName. */
    FriendName("friendName"),
    /** The action addFriendButton. */
    AddFriendButton("addFriendButton"),
}

/** What the state holder of FriendList gives its view and its tests. */
public interface FriendListModeling {
    /** The state the screen is in. */
    public val phase: FriendListPhase

    /** The friends shown. */
    public val friends: List<Friend>

    /** Whether [node] is shown. */
    public fun isVisible(node: FriendListNode): Boolean

    /** Whether [node] can be used. */
    public fun isEnabled(node: FriendListNode): Boolean

    /** Enters the initial state and runs what it runs on entry, to the end. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: FriendListEvent)

    /** What a test observes of the screen, in the vectors' terms. */
    public fun testObserved(): Map<String, JsonElement> =
        mapOf(
            "state" to JsonPrimitive(phase.id),
            "fields" to
                JsonObject(
                    mapOf(
                        "friends" to Wire.json(friends),
                    ),
                ),
            "derived" to JsonObject(emptyMap()),
            "visible" to
                JsonObject(
                    FriendListNode.entries.filter(::isVisible).associate { it.id to JsonPrimitive(isEnabled(it)) },
                ),
        )
}

// AddFriend

/** The states of the screen AddFriend. [id] is the state's ID in the IR. */
public enum class AddFriendPhase(public val id: String) {
    /** The contact picker is shown. */
    Picking("picking"),
    /** The user checks or types the name. */
    Typing("typing"),
    /** The friend is being stored. */
    Saving("saving"),
    /** The screen is closed. */
    Closed("closed"),
}

/** The events of the screen AddFriend. */
public sealed interface AddFriendEvent {
    /** A contact was picked. */
    public data class Picked(public val result: lend.contacts.Picked) : AddFriendEvent

    /** No contact was picked. */
    public data class PickFailed(public val error: String) : AddFriendEvent

    /** The user types the name. */
    public data class NameChanged(public val value: String) : AddFriendEvent

    /** The user saves the friend. */
    public data object SaveTapped : AddFriendEvent

    /** The friend was stored. */
    public data class Saved(public val result: lend.domain.Friend) : AddFriendEvent

    /** The save ended with an error. */
    public data class SaveFailed(public val error: String) : AddFriendEvent

    /** The user closes the screen. */
    public data object CloseTapped : AddFriendEvent

    public companion object {
        /**
         * The event a scenario names, with its arguments decoded; null for a name the screen
         * does not have or arguments that are not of its types.
         */
        public fun decoded(name: String, with: JsonElement): AddFriendEvent? {
            return when (name) {
                "picked" ->
                    Picked(
                        result = Wire.decode<lend.contacts.Picked>(with.at("result")) { return null },
                    )
                "pickFailed" ->
                    PickFailed(
                        error = Wire.decode<String>(with.at("error")) { return null },
                    )
                "nameChanged" ->
                    NameChanged(
                        value = Wire.decode<String>(with.at("value")) { return null },
                    )
                "saveTapped" -> SaveTapped
                "saved" ->
                    Saved(
                        result = Wire.decode<lend.domain.Friend>(with.at("result")) { return null },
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

/** The nodes of the view of AddFriend, in document order. [id] is the node's test tag. */
public enum class AddFriendNode(public val id: String) {
    /** The message typeNote. */
    TypeNote("typeNote"),
    /** The input nameInput. */
    NameInput("nameInput"),
    /** The action saveFriend. */
    SaveFriend("saveFriend"),
    /** The progress savingBusy. */
    SavingBusy("savingBusy"),
    /** The message invalidNote. */
    InvalidNote("invalidNote"),
    /** The message saveError. */
    SaveError("saveError"),
    /** The action closeAdd. */
    CloseAdd("closeAdd"),
}

/** What the state holder of AddFriend gives its view and its tests. */
public interface AddFriendModeling {
    /** The state the screen is in. */
    public val phase: AddFriendPhase

    /** The name, picked or typed. */
    public val name: String

    /** The contact's reference, or empty when typed. */
    public val contact: String

    /** The error of the last attempt, if any. */
    public val failure: String

    /** A name is given. */
    public val canSave: Boolean

    /** Whether [node] is shown. */
    public fun isVisible(node: AddFriendNode): Boolean

    /** Whether [node] can be used. */
    public fun isEnabled(node: AddFriendNode): Boolean

    /** Enters the initial state and runs what it runs on entry, to the end. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: AddFriendEvent)

    /** What a test observes of the screen, in the vectors' terms. */
    public fun testObserved(): Map<String, JsonElement> =
        mapOf(
            "state" to JsonPrimitive(phase.id),
            "fields" to
                JsonObject(
                    mapOf(
                        "name" to Wire.json(name),
                        "contact" to Wire.json(contact),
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
                    AddFriendNode.entries.filter(::isVisible).associate { it.id to JsonPrimitive(isEnabled(it)) },
                ),
        )
}
