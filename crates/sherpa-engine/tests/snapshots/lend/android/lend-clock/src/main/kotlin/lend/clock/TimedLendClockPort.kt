// sherpa: generated lend.clock/timed from lend.clock@0.1.0 key 0e313bb8c490 by android@1.0.0. Do not edit.
package lend.clock

import sherpa.runtime.*

/**
 * lend.clock with the time limits of the IR: a call that takes longer than its limit
 * raises the error the IR names for it.
 */
public class TimedLendClockPort(private val wrapped: LendClockPort) : LendClockPort {
    override suspend fun now(): Timestamp =
        withTimeLimit(1000L, { LendClockException(LendClockError.Unavailable) }) {
            wrapped.now()
        }
}
