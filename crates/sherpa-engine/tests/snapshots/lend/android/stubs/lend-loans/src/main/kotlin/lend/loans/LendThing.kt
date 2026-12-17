package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** Records that a thing was lent to a friend and asks for its reminder. */
public class LendThing(
    private val store: LendLoanStorePort,
    private val reminders: LendRemindersPort,
    private val clock: LendClockPort,
) {
    /**
     * Runs the steps of lendThing.
     * Raises InvalidLoan, SaveFailed, SaveUncertain, ReminderFailed as a [LendLoansException].
     * - readClock (call): Takes the current time as the lent date.
     * - makeDraft (let): The new loan, lent now and due after the days chosen.
     * - validDraft (check): The thing is named and the due date is within a year.
     * - storeIt (call): Saves the new loan.
     * - remind (call): Schedules the reminder for the due date.
     * - giveSaved (return): Gives the loan as stored.
     */
    public suspend operator fun invoke(thing: String, friend: Friend, dueDays: Long): Loan =
        TODO("not implemented: generated stub")
}
