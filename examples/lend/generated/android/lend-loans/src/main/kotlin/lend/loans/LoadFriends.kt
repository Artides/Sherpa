// Generated lend.loans/useCase/loadFriends from lend.loans@0.1.0 key 78ecb4f37531 by android@1.0.0. Do not edit.
package lend.loans

import app.runtime.*
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

/** Gives every saved friend, to lend to one of them. */
public class LoadFriends(
    private val store: LendLoanStorePort,
    private val reminders: LendRemindersPort,
    private val clock: LendClockPort,
) {
    /**
     * Runs the steps of loadFriends.
     * Raises LoadFailed as a [LendLoansException].
     * - readFriends (call): Reads every stored friend.
     * - giveFriends (return): Gives the friends read.
     */
    public suspend operator fun invoke(): List<Friend> {
        val friends =
            try {
                store.listFriends()
            } catch (e: LendLoanStoreException) {
                throw LendLoansException(
                    when (e.error) {
                        LendLoanStoreError.Unavailable -> LendLoansError.LoadFailed
                        else -> throw e
                    },
                )
            }
        return friends
    }
}
