// Generated lend.loans/screenModel/LoanList from lend.loans@0.1.0 key afa1daa7c4b0 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.runtime.*
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

/** The state holder of LoanList. The loans that are lent or due, due ones first. */
public class LoanListModel(
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    private val navigate: suspend (LendLoansRoute) -> Unit,
) : LoanListModeling {
    private val loadLoans = LoadLoans(store, reminders, clock)

    override var phase: LoanListPhase by mutableStateOf(LoanListPhase.Loading)
        private set

    override var loans: List<Loan> by mutableStateOf(emptyList())
        private set

    override var failure: String by mutableStateOf("")
        private set

    override fun isVisible(node: LoanListNode): Boolean =
        when (node) {
            LoanListNode.Busy -> phase == LoanListPhase.Loading
            LoanListNode.LoadError, LoanListNode.RetryButton -> phase == LoanListPhase.Failed
            LoanListNode.NoLoans -> phase == LoanListPhase.Ready && loans.isEmpty()
            LoanListNode.LoanRows -> true
            LoanListNode.LoanRow, LoanListNode.OpenLoanButton -> loans.isNotEmpty()
            LoanListNode.DueBadge -> loans.any { isDue(it) }
            LoanListNode.NewLoanButton, LoanListNode.FriendsButton -> phase == LoanListPhase.Ready
        }

    override fun isEnabled(node: LoanListNode): Boolean = true

    /** Whether the row of [loan] shows the due badge. */
    internal fun isDue(loan: Loan): Boolean = loan.status == LoanStatus.Due

    override suspend fun start() {
        enter(LoanListPhase.Loading)
    }

    override suspend fun send(event: LoanListEvent) {
        when (phase) {
            LoanListPhase.Loading ->
                when (event) {
                    is LoanListEvent.Loaded -> {
                        loans = event.result
                        enter(LoanListPhase.Ready)
                    }
                    is LoanListEvent.LoadFailed -> {
                        failure = event.error
                        enter(LoanListPhase.Failed)
                    }
                    else -> Unit
                }
            LoanListPhase.Ready ->
                when (event) {
                    is LoanListEvent.OpenTapped -> {
                        enter(LoanListPhase.Ready)
                        navigate(LendLoansRoute.OpenLoan(event.loan))
                    }
                    is LoanListEvent.NewTapped -> {
                        enter(LoanListPhase.Ready)
                        navigate(LendLoansRoute.OpenNew)
                    }
                    is LoanListEvent.FriendsTapped -> {
                        enter(LoanListPhase.Ready)
                        navigate(LendLoansRoute.OpenFriends)
                    }
                    is LoanListEvent.Refreshed -> enter(LoanListPhase.Loading)
                    else -> Unit
                }
            LoanListPhase.Failed ->
                when (event) {
                    is LoanListEvent.Refreshed, is LoanListEvent.RetryTapped -> enter(LoanListPhase.Loading)
                    else -> Unit
                }
        }
    }

    /** Moves to [state] and runs what it runs on entry. */
    private suspend fun enter(state: LoanListPhase) {
        phase = state
        if (state == LoanListPhase.Loading) {
            val result =
                try {
                    LoanListEvent.Loaded(loadLoans())
                } catch (e: LendLoansException) {
                    LoanListEvent.LoadFailed(e.error.id)
                }
            send(result)
        }
    }
}
