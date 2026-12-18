// Generated lend.friends/useCase/pickContact from lend.friends@0.1.0 key b9af78ba300a by android@1.0.0. Do not edit.
package lend.friends

import app.runtime.*
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*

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
    public suspend operator fun invoke(): Picked {
        val picked =
            try {
                contacts.pick()
            } catch (e: LendContactsException) {
                throw LendFriendsException(
                    when (e.error) {
                        LendContactsError.Cancelled -> LendFriendsError.PickCancelled
                        LendContactsError.Denied -> LendFriendsError.ContactsDenied
                    },
                )
            }
        return picked
    }
}
