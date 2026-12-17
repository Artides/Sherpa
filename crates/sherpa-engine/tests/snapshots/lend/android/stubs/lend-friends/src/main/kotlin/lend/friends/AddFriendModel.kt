package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import app.runtime.*

/** The state holder of AddFriend. Picks a contact, or types the name, and saves the friend. */
public class AddFriendModel(
    store: LendLoanStorePort,
    contacts: LendContactsPort,
    navigate: suspend (LendFriendsRoute) -> Unit,
) : AddFriendModeling {
    override val phase: AddFriendPhase get() = TODO("not implemented: generated stub")

    override val name: String get() = TODO("not implemented: generated stub")

    override val contact: String get() = TODO("not implemented: generated stub")

    override val failure: String get() = TODO("not implemented: generated stub")

    override val canSave: Boolean get() = TODO("not implemented: generated stub")

    override fun isVisible(node: AddFriendNode): Boolean = TODO("not implemented: generated stub")

    override fun isEnabled(node: AddFriendNode): Boolean = TODO("not implemented: generated stub")

    override suspend fun start(): Unit = TODO("not implemented: generated stub")

    override suspend fun send(event: AddFriendEvent): Unit = TODO("not implemented: generated stub")
}
