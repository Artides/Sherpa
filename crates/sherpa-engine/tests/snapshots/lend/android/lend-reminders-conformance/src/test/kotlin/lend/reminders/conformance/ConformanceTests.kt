// sherpa: generated lend.reminders/conformanceTests from lend.reminders@0.1.0 key 973a1242a03b by android@1.0.0. Do not edit.
package lend.reminders.conformance

import kotlinx.coroutines.test.runTest
import lend.reminders.LendRemindersContract
import lend.reminders.makeLendReminders
import org.junit.Test
import sherpa.runtime.SherpaEnvironment

/**
 * Runs the contract kit of lend.reminders against the module people wrote, native/android/reminders:
 * the port its factory `makeLendReminders` makes, in the port's package. Each call prints one
 * `SHERPA-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            LendRemindersContract.run { makeLendReminders(SherpaEnvironment(testing = true)) }
        }
}
