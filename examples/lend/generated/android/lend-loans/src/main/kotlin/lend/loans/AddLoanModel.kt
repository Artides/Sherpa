// Generated lend.loans/screenModel/AddLoan from lend.loans@0.1.0 key 2499ff885296 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.runtime.*
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

/** The state holder of AddLoan. Records a thing lent to one saved friend. */
public class AddLoanModel(
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    private val navigate: suspend (LendLoansRoute) -> Unit,
) : AddLoanModeling {
    private val loadFriends = LoadFriends(store, reminders, clock)
    private val lendThing = LendThing(store, reminders, clock)

    override var phase: AddLoanPhase by mutableStateOf(AddLoanPhase.Loading)
        private set

    override var friends: List<Friend> by mutableStateOf(emptyList())
        private set

    override var thing: String by mutableStateOf("")
        private set

    override var friend: Friend by mutableStateOf(Friend(id = "", name = ""))
        private set

    override var dueDays: Long by mutableLongStateOf(14L)
        private set

    override var failure: String by mutableStateOf("")
        private set

    override val canSave: Boolean
        get() = phase == AddLoanPhase.Editing && thing.trim() != "" && friend.id != ""

    override fun isVisible(node: AddLoanNode): Boolean =
        when (node) {
            AddLoanNode.FriendsBusy -> phase == AddLoanPhase.Loading
            AddLoanNode.AddFriendFirst -> phase == AddLoanPhase.Editing && friends.isEmpty()
            AddLoanNode.ThingInput,
            AddLoanNode.FriendRows,
            AddLoanNode.DueText,
            AddLoanNode.SoonerButton,
            AddLoanNode.LaterButton,
            AddLoanNode.SaveLoan,
            -> true
            AddLoanNode.PickFriend -> friends.isNotEmpty()
            AddLoanNode.ChosenText -> friend.id != ""
            AddLoanNode.SavingBusy -> phase == AddLoanPhase.Saving
            AddLoanNode.SaveError -> failure == LendLoansError.SaveFailed.id
            AddLoanNode.UncertainNote -> failure == LendLoansError.SaveUncertain.id
            AddLoanNode.ReminderNote -> failure == LendLoansError.ReminderFailed.id
            AddLoanNode.FriendsError -> failure == LendLoansError.LoadFailed.id
            AddLoanNode.CloseForm -> phase == AddLoanPhase.Editing || phase == AddLoanPhase.Settled
        }

    override fun isEnabled(node: AddLoanNode): Boolean =
        when (node) {
            AddLoanNode.SaveLoan -> canSave
            else -> true
        }

    /** Whether the thing field shows its error: what is lent has no valid name. */
    internal val thingRefused: Boolean
        get() = failure == LendLoansError.InvalidLoan.id

    override suspend fun start() {
        phase = AddLoanPhase.Loading
        val result =
            try {
                AddLoanEvent.FriendsLoaded(loadFriends())
            } catch (e: LendLoansException) {
                AddLoanEvent.FriendsFailed(e.error.id)
            }
        send(result)
    }

    override suspend fun send(event: AddLoanEvent) {
        when (phase) {
            AddLoanPhase.Loading ->
                when (event) {
                    is AddLoanEvent.FriendsLoaded -> {
                        friends = event.result
                        phase = AddLoanPhase.Editing
                    }
                    is AddLoanEvent.FriendsFailed -> {
                        failure = event.error
                        phase = AddLoanPhase.Settled
                    }
                    else -> Unit
                }
            AddLoanPhase.Editing -> edit(event)
            AddLoanPhase.Saving ->
                when (event) {
                    is AddLoanEvent.Saved -> {
                        phase = AddLoanPhase.Closed
                        navigate(LendLoansRoute.CloseNew)
                    }
                    is AddLoanEvent.SaveFailed -> {
                        failure = event.error
                        val retryable = event.error == LendLoansError.SaveFailed.id || event.error == LendLoansError.InvalidLoan.id
                        phase = if (retryable) AddLoanPhase.Editing else AddLoanPhase.Settled
                    }
                    else -> Unit
                }
            AddLoanPhase.Settled ->
                when (event) {
                    is AddLoanEvent.CloseTapped -> close()
                    else -> Unit
                }
            AddLoanPhase.Closed -> Unit
        }
    }

    /** Handles [event] while the user fills the form. */
    private suspend fun edit(event: AddLoanEvent) {
        when (event) {
            is AddLoanEvent.ThingChanged -> thing = event.value
            is AddLoanEvent.FriendPicked -> friend = event.picked
            is AddLoanEvent.SoonerTapped -> if (dueDays > 7) dueDays -= 7
            is AddLoanEvent.LaterTapped -> if (dueDays <= 358) dueDays += 7
            is AddLoanEvent.SaveTapped -> if (canSave) save()
            is AddLoanEvent.CloseTapped -> close()
            else -> Unit
        }
    }

    /** Stores the loan the form describes, then handles how it ended. */
    private suspend fun save() {
        failure = ""
        phase = AddLoanPhase.Saving
        val result =
            try {
                AddLoanEvent.Saved(lendThing(thing = thing, friend = friend, dueDays = dueDays))
            } catch (e: LendLoansException) {
                AddLoanEvent.SaveFailed(e.error.id)
            }
        send(result)
    }

    /** Goes back to the list, which reloads. */
    private suspend fun close() {
        phase = AddLoanPhase.Closed
        navigate(LendLoansRoute.CloseNew)
    }
}
