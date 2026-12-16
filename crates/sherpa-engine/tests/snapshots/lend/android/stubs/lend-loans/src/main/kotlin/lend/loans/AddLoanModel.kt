package lend.loans

import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import sherpa.runtime.*

/** The state holder of AddLoan. Records a thing lent to one saved friend. */
public class AddLoanModel(
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    navigate: suspend (LendLoansRoute) -> Unit,
) : AddLoanModeling {
    override val phase: AddLoanPhase get() = TODO("sherpa: not generated")

    override val friends: List<Friend> get() = TODO("sherpa: not generated")

    override val thing: String get() = TODO("sherpa: not generated")

    override val friend: Friend get() = TODO("sherpa: not generated")

    override val dueDays: Long get() = TODO("sherpa: not generated")

    override val failure: String get() = TODO("sherpa: not generated")

    override val canSave: Boolean get() = TODO("sherpa: not generated")

    override fun isVisible(node: AddLoanNode): Boolean = TODO("sherpa: not generated")

    override fun isEnabled(node: AddLoanNode): Boolean = TODO("sherpa: not generated")

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: AddLoanEvent): Unit = TODO("sherpa: not generated")
}
