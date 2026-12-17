package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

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
    public suspend operator fun invoke(loan: Loan): Loan =
        TODO("not implemented: generated stub")
}
