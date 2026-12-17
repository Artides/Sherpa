package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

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
    public suspend operator fun invoke(): List<Friend> =
        TODO("not implemented: generated stub")
}
