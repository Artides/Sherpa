// sherpa: generated lend.reminders/timed from lend.reminders@0.1.0 key e2a26c6357c1 by android@1.0.0. Do not edit.
package lend.reminders

import lend.domain.*
import sherpa.runtime.*

/**
 * lend.reminders with the time limits of the IR: a call that takes longer than its limit
 * raises the error the IR names for it.
 */
public class TimedLendRemindersPort(private val wrapped: LendRemindersPort) : LendRemindersPort {
    override suspend fun schedule(loan: Loan): Boolean =
        withTimeLimit(1000L, { LendRemindersException(LendRemindersError.Unavailable) }) {
            wrapped.schedule(loan)
        }

    override suspend fun cancel(loanId: String): Unit =
        withTimeLimit(1000L, { LendRemindersException(LendRemindersError.Unavailable) }) {
            wrapped.cancel(loanId)
        }
}
