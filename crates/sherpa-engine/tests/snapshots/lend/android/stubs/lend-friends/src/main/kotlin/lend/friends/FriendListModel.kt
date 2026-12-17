package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import app.runtime.*

/** The state holder of FriendList. The saved friends in alphabetical order. */
public class FriendListModel(
    store: LendLoanStorePort,
    contacts: LendContactsPort,
    navigate: suspend (LendFriendsRoute) -> Unit,
) : FriendListModeling {
    override val phase: FriendListPhase get() = TODO("not implemented: generated stub")

    override val friends: List<Friend> get() = TODO("not implemented: generated stub")

    override fun isVisible(node: FriendListNode): Boolean = TODO("not implemented: generated stub")

    override fun isEnabled(node: FriendListNode): Boolean = TODO("not implemented: generated stub")

    override suspend fun start(): Unit = TODO("not implemented: generated stub")

    override suspend fun send(event: FriendListEvent): Unit = TODO("not implemented: generated stub")
}
