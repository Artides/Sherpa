// Generated lend.loans/useCase/loseLoan from lend.loans@0.1.0 key 107557da6c0f by android@1.0.0. Do not edit.
package lend.loans

import app.runtime.*
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

/** Records that a lent thing is not coming back and cancels its reminder. */
public class LoseLoan(
    private val store: LendLoanStorePort,
    private val reminders: LendRemindersPort,
    private val clock: LendClockPort,
) {
    /**
     * Runs the steps of loseLoan.
     * Raises NotOnLoan, SaveFailed, SaveUncertain, ReminderFailed as a [LendLoansException].
     * - giveUp (apply): The loan becomes lost.
     * - storeLost (call): Saves the loan as lost.
     * - cancelLost (call): No reminder for a lost loan.
     * - giveLost (return): Gives the loan as stored.
     */
    public suspend operator fun invoke(loan: Loan): Loan {
        val changed =
            LoanLifecycle.apply(LoanLifecycle.Event.MarkLost, loan)
                ?: throw LendLoansException(LendLoansError.NotOnLoan)
        val saved = storeLoan(changed)
        try {
            reminders.cancel(saved.id)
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
