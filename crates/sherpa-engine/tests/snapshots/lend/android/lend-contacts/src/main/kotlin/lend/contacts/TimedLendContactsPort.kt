// sherpa: generated lend.contacts/timed from lend.contacts@0.1.0 key 51a47e8ed7bf by android@1.0.0. Do not edit.
package lend.contacts

import sherpa.runtime.*

/**
 * lend.contacts with the time limits of the IR: a call that takes longer than its limit
 * raises the error the IR names for it.
 */
public class TimedLendContactsPort(private val wrapped: LendContactsPort) : LendContactsPort {
    override suspend fun pick(): Picked =
        withTimeLimit(600000L, { LendContactsException(LendContactsError.Cancelled) }) {
            wrapped.pick()
        }
}
