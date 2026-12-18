// Generated lend.friends/useCase/loadFriends from lend.friends@0.1.0 key 1e3f88ff3c20 by android@1.0.0. Do not edit.
package lend.friends

import app.runtime.*
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*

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
    public suspend operator fun invoke(): List<Friend> {
        val friends =
            try {
                store.listFriends()
            } catch (e: LendLoanStoreException) {
                throw LendFriendsException(
                    when (e.error) {
                        LendLoanStoreError.Unavailable -> LendFriendsError.LoadFailed
                        else -> throw e
                    },
                )
            }
        return friends
    }
}
