package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import sherpa.runtime.*

/** The state holder of FriendList. The saved friends in alphabetical order. */
public class FriendListModel(
    store: LendLoanStorePort,
    contacts: LendContactsPort,
    navigate: suspend (LendFriendsRoute) -> Unit,
) : FriendListModeling {
    override val phase: FriendListPhase get() = TODO("sherpa: not generated")

    override val friends: List<Friend> get() = TODO("sherpa: not generated")

    override fun isVisible(node: FriendListNode): Boolean = TODO("sherpa: not generated")

    override fun isEnabled(node: FriendListNode): Boolean = TODO("sherpa: not generated")

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: FriendListEvent): Unit = TODO("sherpa: not generated")
}
