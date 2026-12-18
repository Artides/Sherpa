// Generated lend.friends/screenModel/FriendList from lend.friends@0.1.0 key f4d116614693 by android@1.0.0. Do not edit.
package lend.friends

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.runtime.*
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*

/** The state holder of FriendList. The saved friends in alphabetical order. */
public class FriendListModel(
    store: LendLoanStorePort,
    contacts: LendContactsPort,
    private val navigate: suspend (LendFriendsRoute) -> Unit,
) : FriendListModeling {
    private val loadFriends = LoadFriends(store, contacts)

    override var phase: FriendListPhase by mutableStateOf(FriendListPhase.Loading)
        private set

    override var friends: List<Friend> by mutableStateOf(emptyList())
        private set

    override fun isVisible(node: FriendListNode): Boolean =
        when (node) {
            FriendListNode.Busy -> phase == FriendListPhase.Loading
            FriendListNode.LoadError, FriendListNode.RetryButton -> phase == FriendListPhase.Failed
            FriendListNode.FriendRows -> true
            FriendListNode.FriendName -> friends.isNotEmpty()
            FriendListNode.AddFriendButton -> phase == FriendListPhase.Ready
        }

    override fun isEnabled(node: FriendListNode): Boolean = true

    override suspend fun start() {
        enter(FriendListPhase.Loading)
    }

    override suspend fun send(event: FriendListEvent) {
        when (phase) {
            FriendListPhase.Loading ->
                when (event) {
                    is FriendListEvent.Loaded -> {
                        friends = event.result
                        enter(FriendListPhase.Ready)
                    }
                    is FriendListEvent.LoadFailed -> enter(FriendListPhase.Failed)
                    else -> Unit
                }
            FriendListPhase.Ready ->
                when (event) {
                    is FriendListEvent.AddTapped -> {
                        enter(FriendListPhase.Ready)
                        navigate(LendFriendsRoute.OpenAdd)
                    }
                    is FriendListEvent.Refreshed -> enter(FriendListPhase.Loading)
                    else -> Unit
                }
            FriendListPhase.Failed ->
                when (event) {
                    is FriendListEvent.Refreshed, is FriendListEvent.RetryTapped -> enter(FriendListPhase.Loading)
                    else -> Unit
                }
        }
    }

    /** Moves to [state] and runs what it runs on entry. */
    private suspend fun enter(state: FriendListPhase) {
        phase = state
        if (state == FriendListPhase.Loading) {
            val result =
                try {
                    FriendListEvent.Loaded(loadFriends())
                } catch (e: LendFriendsException) {
                    FriendListEvent.LoadFailed(e.error.id)
                }
            send(result)
        }
    }
}
