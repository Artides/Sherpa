// Generated lend.friends/screenModel/AddFriend from lend.friends@0.1.0 key 8ac71d93d65d by android@1.0.0. Do not edit.
package lend.friends

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.runtime.*
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*

/** The state holder of AddFriend. Picks a contact, or types the name, and saves the friend. */
public class AddFriendModel(
    store: LendLoanStorePort,
    contacts: LendContactsPort,
    private val navigate: suspend (LendFriendsRoute) -> Unit,
) : AddFriendModeling {
    private val pickContact = PickContact(store, contacts)
    private val addFriend = AddFriend(store, contacts)

    override var phase: AddFriendPhase by mutableStateOf(AddFriendPhase.Picking)
        private set

    override var name: String by mutableStateOf("")
        private set

    override var contact: String by mutableStateOf("")
        private set

    override var failure: String by mutableStateOf("")
        private set

    override val canSave: Boolean
        get() = phase == AddFriendPhase.Typing && name.trim() != ""

    override fun isVisible(node: AddFriendNode): Boolean =
        when (node) {
            AddFriendNode.TypeNote -> failure == LendFriendsError.ContactsDenied.id || failure == LendFriendsError.PickCancelled.id
            AddFriendNode.NameInput, AddFriendNode.SaveFriend -> true
            AddFriendNode.SavingBusy -> phase == AddFriendPhase.Saving
            AddFriendNode.InvalidNote -> failure == LendFriendsError.InvalidName.id
            AddFriendNode.SaveError -> failure == LendFriendsError.SaveFailed.id
            AddFriendNode.CloseAdd -> phase == AddFriendPhase.Typing
        }

    override fun isEnabled(node: AddFriendNode): Boolean =
        when (node) {
            AddFriendNode.SaveFriend -> canSave
            else -> true
        }

    /** Whether the name field shows its error: the name is invalid or taken. */
    internal val nameRefused: Boolean
        get() = failure == LendFriendsError.InvalidName.id || failure == LendFriendsError.DuplicateName.id

    override suspend fun start() {
        phase = AddFriendPhase.Picking
        val result =
            try {
                AddFriendEvent.Picked(pickContact())
            } catch (e: LendFriendsException) {
                AddFriendEvent.PickFailed(e.error.id)
            }
        send(result)
    }

    override suspend fun send(event: AddFriendEvent) {
        when (phase) {
            AddFriendPhase.Picking ->
                when (event) {
                    is AddFriendEvent.Picked -> {
                        contact = event.result.reference
                        name = event.result.name
                        phase = AddFriendPhase.Typing
                    }
                    is AddFriendEvent.PickFailed -> {
                        failure = event.error
                        phase = AddFriendPhase.Typing
                    }
                    else -> Unit
                }
            AddFriendPhase.Typing ->
                when (event) {
                    is AddFriendEvent.NameChanged -> {
                        contact = ""
                        name = event.value
                    }
                    is AddFriendEvent.SaveTapped -> if (canSave) save()
                    is AddFriendEvent.CloseTapped -> {
                        phase = AddFriendPhase.Closed
                        navigate(LendFriendsRoute.CloseAdd)
                    }
                    else -> Unit
                }
            AddFriendPhase.Saving ->
                when (event) {
                    is AddFriendEvent.Saved -> {
                        phase = AddFriendPhase.Closed
                        navigate(LendFriendsRoute.CloseAdd)
                    }
                    is AddFriendEvent.SaveFailed -> {
                        failure = event.error
                        phase = AddFriendPhase.Typing
                    }
                    else -> Unit
                }
            AddFriendPhase.Closed -> Unit
        }
    }

    /** Stores the friend with the name and contact given, then handles how it ended. */
    private suspend fun save() {
        failure = ""
        phase = AddFriendPhase.Saving
        val result =
            try {
                AddFriendEvent.Saved(addFriend(name = name, contact = contact))
            } catch (e: LendFriendsException) {
                AddFriendEvent.SaveFailed(e.error.id)
            }
        send(result)
    }
}
