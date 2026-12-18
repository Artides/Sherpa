// Generated lend.contacts/conformanceTests from lend.contacts@0.1.0 key 618c45088fa2 by android@1.0.0. Do not edit.
package lend.contacts.conformance

import kotlinx.coroutines.test.runTest
import lend.contacts.LendContactsContract
import lend.contacts.makeLendContacts
import org.junit.Test
import app.runtime.AppEnvironment

/**
 * Runs the contract kit of lend.contacts against the module people wrote, native/android/contacts:
 * the port its factory `makeLendContacts` makes, in the port's package. Each call prints one
 * `PORT-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            LendContactsContract.run { makeLendContacts(AppEnvironment(testing = true)) }
        }
}
