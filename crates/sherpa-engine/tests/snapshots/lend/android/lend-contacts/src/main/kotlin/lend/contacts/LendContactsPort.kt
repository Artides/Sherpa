// sherpa: generated lend.contacts/port from lend.contacts@0.1.0 key 44bf79ef0d6e by android@1.0.0. Do not edit.
package lend.contacts

import sherpa.runtime.*

/** The errors of lend.contacts. [id] is the error's ID in the IR. */
public enum class LendContactsError(public val id: String) {
    /** The user refused access to contacts. */
    Denied("Denied"),
    /** The user closed the picker without choosing. */
    Cancelled("Cancelled"),
    ;

    public companion object {
        /** The error whose ID is [id]; null when lend.contacts has none. */
        public fun of(id: String): LendContactsError? = entries.firstOrNull { it.id == id }
    }
}

/** An error of [LendContactsPort], raised by one of its calls. */
public class LendContactsException(public val error: LendContactsError) : Exception(error.id)

/**
 * Lets the user pick one contact and gives its name.
 *
 * A call raises an error of the IR as a [LendContactsException] holding it.
 */
public interface LendContactsPort {
    /**
     * Shows the phone's picker and gives the one contact chosen.
     *
     * Raises [LendContactsError.Denied], with effect none.
     * Raises [LendContactsError.Cancelled], with effect none.
     */
    public suspend fun pick(): Picked
}
