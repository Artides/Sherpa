package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** Records that a lent thing came back and cancels its reminder. */
public class ReturnLoan(
    private val store: LendLoanStorePort,
    private val reminders: LendRemindersPort,
    private val clock: LendClockPort,
) {
    /**
     * Runs the steps of returnLoan.
     * Raises NotOnLoan, SaveFailed, SaveUncertain, ReminderFailed as a [LendLoansException].
     * - giveBack (apply): The loan becomes returned.
     * - storeReturned (call): Saves the loan as returned.
     * - cancelReturned (call): No reminder for a returned loan.
     * - giveReturned (return): Gives the loan as stored.
     */
    public suspend operator fun invoke(loan: Loan): Loan =
        TODO("not implemented: generated stub")
}
