package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import sherpa.runtime.*

/** The state holder of LoanDetail. One loan, with actions to mark it returned or lost. */
public class LoanDetailModel(
    loan: Loan,
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    navigate: suspend (LendLoansRoute) -> Unit,
) : LoanDetailModeling {
    override val phase: LoanDetailPhase get() = TODO("sherpa: not generated")

    override val current: Loan get() = TODO("sherpa: not generated")

    override val failure: String get() = TODO("sherpa: not generated")

    override fun isVisible(node: LoanDetailNode): Boolean = TODO("sherpa: not generated")

    override fun isEnabled(node: LoanDetailNode): Boolean = TODO("sherpa: not generated")

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: LoanDetailEvent): Unit = TODO("sherpa: not generated")
}
