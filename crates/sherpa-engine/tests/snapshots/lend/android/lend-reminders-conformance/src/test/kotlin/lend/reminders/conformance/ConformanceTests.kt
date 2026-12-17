// Generated lend.reminders/conformanceTests from lend.reminders@0.1.0 key 0992ebff0a6f by android@1.0.0. Do not edit.
package lend.reminders.conformance

import kotlinx.coroutines.test.runTest
import lend.reminders.LendRemindersContract
import lend.reminders.makeLendReminders
import org.junit.Test
import app.runtime.AppEnvironment

/**
 * Runs the contract kit of lend.reminders against the module people wrote, native/android/reminders:
 * the port its factory `makeLendReminders` makes, in the port's package. Each call prints one
 * `PORT-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            LendRemindersContract.run { makeLendReminders(AppEnvironment(testing = true)) }
        }
}
