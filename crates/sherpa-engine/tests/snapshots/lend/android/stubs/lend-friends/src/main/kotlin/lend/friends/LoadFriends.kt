package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import sherpa.runtime.*

/** Gives every saved friend. */
public class LoadFriends(
    private val store: LendLoanStorePort,
    private val contacts: LendContactsPort,
) {
    /**
     * Runs the steps of loadFriends.
     * Raises LoadFailed as a [LendFriendsException].
     * - readFriends (call): Reads every stored friend.
     * - giveFriends (return): Gives the friends read.
     */
    public suspend operator fun invoke(): List<Friend> =
        TODO("sherpa: not generated")
}
