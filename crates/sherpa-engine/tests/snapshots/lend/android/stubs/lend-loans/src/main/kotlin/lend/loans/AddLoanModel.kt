package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/** The state holder of AddLoan. Records a thing lent to one saved friend. */
public class AddLoanModel(
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    navigate: suspend (LendLoansRoute) -> Unit,
) : AddLoanModeling {
    override val phase: AddLoanPhase get() = TODO("not implemented: generated stub")

    override val friends: List<Friend> get() = TODO("not implemented: generated stub")

    override val thing: String get() = TODO("not implemented: generated stub")

    override val friend: Friend get() = TODO("not implemented: generated stub")

    override val dueDays: Long get() = TODO("not implemented: generated stub")

    override val failure: String get() = TODO("not implemented: generated stub")

    override val canSave: Boolean get() = TODO("not implemented: generated stub")

    override fun isVisible(node: AddLoanNode): Boolean = TODO("not implemented: generated stub")

    override fun isEnabled(node: AddLoanNode): Boolean = TODO("not implemented: generated stub")

    override suspend fun start(): Unit = TODO("not implemented: generated stub")

    override suspend fun send(event: AddLoanEvent): Unit = TODO("not implemented: generated stub")
}
