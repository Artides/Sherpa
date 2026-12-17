package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** The state holder of LoanList. The loans that are lent or due, due ones first. */
public class LoanListModel(
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    navigate: suspend (LendLoansRoute) -> Unit,
) : LoanListModeling {
    override val phase: LoanListPhase get() = TODO("not implemented: generated stub")

    override val loans: List<Loan> get() = TODO("not implemented: generated stub")

    override val failure: String get() = TODO("not implemented: generated stub")

    override fun isVisible(node: LoanListNode): Boolean = TODO("not implemented: generated stub")

    override fun isEnabled(node: LoanListNode): Boolean = TODO("not implemented: generated stub")

    override suspend fun start(): Unit = TODO("not implemented: generated stub")

    override suspend fun send(event: LoanListEvent): Unit = TODO("not implemented: generated stub")
}
