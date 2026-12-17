// sherpa: generated lend.app/endToEndTests/friendsFeature from lend.app@0.1.0 key c62e16176605 by android@1.0.0. Do not edit.
package lend.app

import kotlinx.coroutines.test.runTest
import lend.clock.*
import lend.contacts.*
import lend.friends.*
import lend.loanstore.*
import lend.loans.*
import lend.reminders.*
import org.junit.Test
import sherpa.runtime.testing.Script
import sherpa.runtime.testing.Vectors
import sherpa.runtime.testing.replay

/**
 * The scenarios of lend.friends replayed through the app's root, with every port scripted
 * under the alias lend.friends gives it. Each step prints one `SHERPA-OBSERVED` line in the
 * suite `e2e:friends`.
 */
class FriendsEndToEndTests {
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
            val root =
                LendAppRoot(
                    clock = FakeLendClockPort(script, "clock"),
                    contacts = { FakeLendContactsPort(script, "contacts") },
                    reminders = FakeLendRemindersPort(script, "reminders"),
                    store = FakeLendLoanStorePort(script, "store"),
                )
            val vectors = Vectors.read("friends.vectors.json")
            replay("e2e:friends", id, vectors, script, root.attachFriends())
        }
}
