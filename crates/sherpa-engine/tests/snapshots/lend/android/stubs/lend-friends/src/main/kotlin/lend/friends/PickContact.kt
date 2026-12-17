package lend.friends

import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import app.runtime.*

/** Lets the user pick one contact and gives its name and reference. */
public class PickContact(
    private val store: LendLoanStorePort,
    private val contacts: LendContactsPort,
) {
    /**
     * Runs the steps of pickContact.
     * Raises ContactsDenied, PickCancelled as a [LendFriendsException].
     * - showPicker (call): Shows the phone's contact picker.
     * - givePicked (return): Gives the contact picked.
     */
    public suspend operator fun invoke(): Picked =
        TODO("not implemented: generated stub")
}
