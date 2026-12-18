// Generated lend.loans/useCase/loadLoans from lend.loans@0.1.0 key 732d23940238 by android@1.0.0. Do not edit.
package lend.loans

import app.runtime.*
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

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
    public suspend operator fun invoke(): List<Loan> {
        val all =
            try {
                store.listLoans()
            } catch (e: LendLoanStoreException) {
                throw LendLoansException(
                    when (e.error) {
                        LendLoanStoreError.Unavailable -> LendLoansError.LoadFailed
                        else -> throw e
                    },
                )
            }
        return all.filter { it.status == LoanStatus.Lent || it.status == LoanStatus.Due }
    }
}
