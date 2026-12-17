package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** The state holder of LoanDetail. One loan, with actions to mark it returned or lost. */
public class LoanDetailModel(
    loan: Loan,
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    navigate: suspend (LendLoansRoute) -> Unit,
) : LoanDetailModeling {
    override val phase: LoanDetailPhase get() = TODO("not implemented: generated stub")

    override val current: Loan get() = TODO("not implemented: generated stub")

    override val failure: String get() = TODO("not implemented: generated stub")

    override fun isVisible(node: LoanDetailNode): Boolean = TODO("not implemented: generated stub")

    override fun isEnabled(node: LoanDetailNode): Boolean = TODO("not implemented: generated stub")

    override suspend fun start(): Unit = TODO("not implemented: generated stub")

    override suspend fun send(event: LoanDetailEvent): Unit = TODO("not implemented: generated stub")
}
