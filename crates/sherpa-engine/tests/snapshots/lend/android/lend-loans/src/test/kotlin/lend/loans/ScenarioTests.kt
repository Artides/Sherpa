// sherpa: generated lend.loans/scenarioTests from lend.loans@0.1.0 key 8d3c3dfd4742 by android@1.0.0. Do not edit.
package lend.loans

import kotlinx.coroutines.test.runTest
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import org.junit.Test
import sherpa.runtime.testing.Script
import sherpa.runtime.testing.Vectors
import sherpa.runtime.testing.replay

/**
 * The scenarios of lend.loans, replayed step by step from the vectors. Each step prints one
 * `SHERPA-OBSERVED` line; the engine compares them with what the interpreter recorded.
 */
class ScenarioTests {
    @Test
    fun test_lendOne() = scenario("lendOne")

    @Test
    fun test_saveTimesOut() = scenario("saveTimesOut")

    @Test
    fun test_saveFails() = scenario("saveFails")

    @Test
    fun test_thingTooLong() = scenario("thingTooLong")

    @Test
    fun test_noFriendYet() = scenario("noFriendYet")

    @Test
    fun test_loansNotRead() = scenario("loansNotRead")

    @Test
    fun test_returnOne() = scenario("returnOne")

    @Test
    fun test_loseOne() = scenario("loseOne")

    @Test
    fun test_closedTwice() = scenario("closedTwice")

    @Test
    fun test_reminderNotCancelled() = scenario("reminderNotCancelled")

    @Test
    fun test_retryLoans() = scenario("retryLoans")

    @Test
    fun test_friendsNotReadInForm() = scenario("friendsNotReadInForm")

    @Test
    fun test_dueSooner() = scenario("dueSooner")

    @Test
    fun test_dueAtEarliest() = scenario("dueAtEarliest")

    @Test
    fun test_dueLater() = scenario("dueLater")

    @Test
    fun test_dueAtLatest() = scenario("dueAtLatest")

    @Test
    fun test_saveNeedsFriend() = scenario("saveNeedsFriend")

    @Test
    fun test_clockUnavailable() = scenario("clockUnavailable")

    @Test
    fun test_reminderNotScheduled() = scenario("reminderNotScheduled")

    @Test
    fun test_returnNotSaved() = scenario("returnNotSaved")

    @Test
    fun test_loseNotLent() = scenario("loseNotLent")

    @Test
    fun test_lostTimesOut() = scenario("lostTimesOut")

    @Test
    fun test_lostNotSaved() = scenario("lostNotSaved")

    @Test
    fun test_lostReminderStays() = scenario("lostReminderStays")

    @Test
    fun test_friendsFromList() = scenario("friendsFromList")

    private fun scenario(id: String) =
        runTest {
            val script = Script()
            val flow =
                LendLoansFlow(
                    store = FakeLendLoanStorePort(script, "store"),
                    reminders = FakeLendRemindersPort(script, "reminders"),
                    clock = FakeLendClockPort(script, "clock"),
                )
            replay("lend.loans", id, Vectors.read("vectors.json"), script, flow)
        }
}
