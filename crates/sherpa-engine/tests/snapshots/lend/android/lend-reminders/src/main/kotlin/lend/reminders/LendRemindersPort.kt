// sherpa: generated lend.reminders/port from lend.reminders@0.1.0 key 750cceebff86 by android@1.0.0. Do not edit.
package lend.reminders

import lend.domain.*
import sherpa.runtime.*

/** The errors of lend.reminders. [id] is the error's ID in the IR. */
public enum class LendRemindersError(public val id: String) {
    /** The phone did not answer; no reminder was changed. */
    Unavailable("Unavailable"),
    ;

    public companion object {
        /** The error whose ID is [id]; null when lend.reminders has none. */
        public fun of(id: String): LendRemindersError? = entries.firstOrNull { it.id == id }
    }
}

/** An error of [LendRemindersPort], raised by one of its calls. */
public class LendRemindersException(public val error: LendRemindersError) : Exception(error.id)

/**
 * Reminds the user on a loan's due date; may be off.
 *
 * A call raises an error of the IR as a [LendRemindersException] holding it.
 */
public interface LendRemindersPort {
    /**
     * Asks for one reminder at 09:00 on the loan's due date; answers whether it was scheduled.
     *
     * Raises [LendRemindersError.Unavailable], with effect none.
     */
    public suspend fun schedule(loan: Loan): Boolean

    /**
     * Cancels the loan's reminder, if any.
     *
     * Raises [LendRemindersError.Unavailable], with effect none.
     */
    public suspend fun cancel(loanId: String): Unit
}
