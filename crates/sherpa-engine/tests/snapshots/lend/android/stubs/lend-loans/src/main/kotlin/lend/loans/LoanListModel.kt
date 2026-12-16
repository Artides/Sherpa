package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import sherpa.runtime.*

/** The state holder of LoanList. The loans that are lent or due, due ones first. */
public class LoanListModel(
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    navigate: suspend (LendLoansRoute) -> Unit,
) : LoanListModeling {
    override val phase: LoanListPhase get() = TODO("sherpa: not generated")

    override val loans: List<Loan> get() = TODO("sherpa: not generated")

    override val failure: String get() = TODO("sherpa: not generated")

    override fun isVisible(node: LoanListNode): Boolean = TODO("sherpa: not generated")

    override fun isEnabled(node: LoanListNode): Boolean = TODO("sherpa: not generated")

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: LoanListEvent): Unit = TODO("sherpa: not generated")
}
