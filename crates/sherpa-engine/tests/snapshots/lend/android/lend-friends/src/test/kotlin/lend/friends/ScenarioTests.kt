// sherpa: generated lend.friends/scenarioTests from lend.friends@0.1.0 key ac70a2b74ca6 by android@1.0.0. Do not edit.
package lend.friends

import kotlinx.coroutines.test.runTest
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import org.junit.Test
import sherpa.runtime.testing.Script
import sherpa.runtime.testing.Vectors
import sherpa.runtime.testing.replay

/**
 * The scenarios of lend.friends, replayed step by step from the vectors. Each step prints one
 * `SHERPA-OBSERVED` line; the engine compares them with what the interpreter recorded.
 */
class ScenarioTests {
    @Test
    fun test_addFromContacts() = scenario("addFromContacts")

    @Test
    fun test_contactsRefused() = scenario("contactsRefused")

    @Test
    fun test_pickerClosed() = scenario("pickerClosed")

    @Test
    fun test_sameNameTwice() = scenario("sameNameTwice")

    @Test
    fun test_nameTooLong() = scenario("nameTooLong")

    @Test
    fun test_friendNotSaved() = scenario("friendNotSaved")

    @Test
    fun test_friendsNotRead() = scenario("friendsNotRead")

    @Test
    fun test_retryFriends() = scenario("retryFriends")

    @Test
    fun test_typingClearsContact() = scenario("typingClearsContact")

    @Test
    fun test_saveNeedsName() = scenario("saveNeedsName")

    @Test
    fun test_closeAddFriend() = scenario("closeAddFriend")

    @Test
    fun test_friendStoreUnavailable() = scenario("friendStoreUnavailable")

    private fun scenario(id: String) =
        runTest {
            val script = Script()
            val flow =
                LendFriendsFlow(
                    store = FakeLendLoanStorePort(script, "store"),
                    contacts = FakeLendContactsPort(script, "contacts"),
                )
            replay("lend.friends", id, Vectors.read("vectors.json"), script, flow)
        }
}
