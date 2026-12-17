// sherpa: generated lend.contacts/conformanceTests from lend.contacts@0.1.0 key 4b0b164d6632 by android@1.0.0. Do not edit.
package lend.contacts.conformance

import kotlinx.coroutines.test.runTest
import lend.contacts.LendContactsContract
import lend.contacts.makeLendContacts
import org.junit.Test
import sherpa.runtime.SherpaEnvironment

/**
 * Runs the contract kit of lend.contacts against the module people wrote, native/android/contacts:
 * the port its factory `makeLendContacts` makes, in the port's package. Each call prints one
 * `SHERPA-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            LendContactsContract.run { makeLendContacts(SherpaEnvironment(testing = true)) }
        }
}
