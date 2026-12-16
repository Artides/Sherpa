// sherpa: generated lend.clock/conformanceTests from lend.clock@0.1.0 key 3cd745dc57e7 by android@1.0.0. Do not edit.
package lend.clock.conformance

import kotlinx.coroutines.test.runTest
import lend.clock.LendClockContract
import lend.clock.makeLendClock
import org.junit.Test
import sherpa.runtime.SherpaEnvironment

/**
 * Runs the contract kit of lend.clock against the module people wrote, native/android/clock:
 * the port its factory `makeLendClock` makes, in the port's package. Each call prints one
 * `SHERPA-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            LendClockContract.run { makeLendClock(SherpaEnvironment(testing = true)) }
        }
}
