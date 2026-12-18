// Generated lend.friends/useCase/addFriend from lend.friends@0.1.0 key da366fd4640a by android@1.0.0. Do not edit.
package lend.friends

import app.runtime.*
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*

/** Saves a friend whose name no other friend has, ignoring case. */
public class AddFriend(
    private val store: LendLoanStorePort,
    private val contacts: LendContactsPort,
) {
    /**
     * Runs the steps of addFriend.
     * Raises InvalidName, DuplicateName, SaveFailed as a [LendFriendsException].
     * - readExisting (call): Reads the friends already saved.
     * - nameIsNew (check): No saved friend has the same name, ignoring case.
     * - makeFriend (let): The new friend, with the contact reference when there is one.
     * - validFriend (check): The name is not blank and at most 60 characters.
     * - storeFriend (call): Saves the new friend.
     * - giveSaved (return): Gives the friend as stored.
     */
    public suspend operator fun invoke(name: String, contact: String): Friend {
        val existing = stored { store.listFriends() }
        val wanted = asciiLower(name.trim())
        if (existing.any { asciiLower(it.name) == wanted }) {
            throw LendFriendsException(LendFriendsError.DuplicateName)
        }
        val draft =
            if (contact == "") {
                Friend(id = "", name = name.trim())
            } else {
                Friend(id = "", name = name.trim(), contact = contact)
            }
        if (draft.brokenInvariant() != null) {
            throw LendFriendsException(LendFriendsError.InvalidName)
        }
        val saved = stored { store.saveFriend(draft) }
        return saved
    }

    /** A call of the store, its Unavailable raised as SaveFailed. */
    private suspend fun <T> stored(call: suspend () -> T): T =
        try {
            call()
        } catch (e: LendLoanStoreException) {
            throw LendFriendsException(
                when (e.error) {
                    LendLoanStoreError.Unavailable -> LendFriendsError.SaveFailed
                    else -> throw e
                },
            )
        }

    /** [text] with only the ASCII letters lowered, as the IR's `lowerAscii` does. */
    private fun asciiLower(text: String): String = text.map { if (it in 'A'..'Z') it + 32 else it }.joinToString("")
}
