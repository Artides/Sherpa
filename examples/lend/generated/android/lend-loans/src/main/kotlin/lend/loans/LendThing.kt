// Generated lend.loans/useCase/lendThing from lend.loans@0.1.0 key d5aa82f4e464 by android@1.0.0. Do not edit.
package lend.loans

import app.runtime.*
import java.time.Duration
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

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
    public suspend operator fun invoke(thing: String, friend: Friend, dueDays: Long): Loan {
        val now =
            try {
                clock.now()
            } catch (e: LendClockException) {
                throw LendLoansException(
                    when (e.error) {
                        LendClockError.Unavailable -> LendLoansError.SaveFailed
                    },
                )
            }
        val draft =
            Loan(
                id = "",
                thing = thing,
                friend = friend,
                lentOn = now,
                dueOn = now.plus(Duration.ofHours(dueDays * 24)),
                status = LoanStatus.Lent,
            )
        if (draft.brokenInvariant() != null) {
            throw LendLoansException(LendLoansError.InvalidLoan)
        }
        val saved = storeLoan(draft)
        try {
            reminders.schedule(saved)
        } catch (e: LendRemindersException) {
            throw LendLoansException(
                when (e.error) {
                    LendRemindersError.Unavailable -> LendLoansError.ReminderFailed
                },
            )
        }
        return saved
    }

    /** Stores [loan], the store's errors raised as the feature's. */
    private suspend fun storeLoan(loan: Loan): Loan =
        try {
            store.saveLoan(loan)
        } catch (e: LendLoanStoreException) {
            throw LendLoansException(
                when (e.error) {
                    LendLoanStoreError.Unavailable -> LendLoansError.SaveFailed
                    LendLoanStoreError.TimedOut -> LendLoansError.SaveUncertain
                },
            )
        }
}
