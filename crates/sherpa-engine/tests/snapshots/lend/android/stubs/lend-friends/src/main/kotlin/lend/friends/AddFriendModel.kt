package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import sherpa.runtime.*

/** The state holder of AddFriend. Picks a contact, or types the name, and saves the friend. */
public class AddFriendModel(
    store: LendLoanStorePort,
    contacts: LendContactsPort,
    navigate: suspend (LendFriendsRoute) -> Unit,
) : AddFriendModeling {
    override val phase: AddFriendPhase get() = TODO("sherpa: not generated")

    override val name: String get() = TODO("sherpa: not generated")

    override val contact: String get() = TODO("sherpa: not generated")

    override val failure: String get() = TODO("sherpa: not generated")

    override val canSave: Boolean get() = TODO("sherpa: not generated")

    override fun isVisible(node: AddFriendNode): Boolean = TODO("sherpa: not generated")

    override fun isEnabled(node: AddFriendNode): Boolean = TODO("sherpa: not generated")

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: AddFriendEvent): Unit = TODO("sherpa: not generated")
}
