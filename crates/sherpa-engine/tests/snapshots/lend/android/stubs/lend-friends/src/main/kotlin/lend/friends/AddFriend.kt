package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import app.runtime.*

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
    public suspend operator fun invoke(name: String, contact: String): Friend =
        TODO("not implemented: generated stub")
}
