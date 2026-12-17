package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** Gives the loans that are lent or due. */
public class LoadLoans(
    private val store: LendLoanStorePort,
    private val reminders: LendRemindersPort,
    private val clock: LendClockPort,
) {
    /**
     * Runs the steps of loadLoans.
     * Raises LoadFailed as a [LendLoansException].
     * - readLoans (call): Reads every stored loan.
     * - giveOpen (return): Keeps the loans that are lent or due.
     */
    public suspend operator fun invoke(): List<Loan> =
        TODO("not implemented: generated stub")
}
