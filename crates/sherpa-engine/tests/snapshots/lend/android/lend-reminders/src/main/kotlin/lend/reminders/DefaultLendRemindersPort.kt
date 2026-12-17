// Generated lend.reminders/portDefault from lend.reminders@0.1.0 key 280a61f69589 by android@1.0.0. Do not edit.
package lend.reminders

import lend.domain.*
import app.runtime.*

/**
 * lend.reminders when the app has no implementation of it on this platform. The port is
 * optional, so each call gives the default the IR names, or else the first error it may raise,
 * and the features carry on without it.
 */
public class DefaultLendRemindersPort : LendRemindersPort {
    override suspend fun schedule(loan: Loan): Boolean =
        Wire.decode<Boolean>(Wire.parse("false"))

    override suspend fun cancel(loanId: String): Unit =
        throw LendRemindersException(LendRemindersError.Unavailable)
}
