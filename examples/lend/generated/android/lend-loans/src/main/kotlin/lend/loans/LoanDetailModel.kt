// Generated lend.loans/screenModel/LoanDetail from lend.loans@0.1.0 key 261a0df622e3 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.runtime.*
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*

/** The state holder of LoanDetail. One loan, with actions to mark it returned or lost. */
public class LoanDetailModel(
    loan: Loan,
    store: LendLoanStorePort,
    reminders: LendRemindersPort,
    clock: LendClockPort,
    private val navigate: suspend (LendLoansRoute) -> Unit,
) : LoanDetailModeling {
    private val returnLoan = ReturnLoan(store, reminders, clock)
    private val loseLoan = LoseLoan(store, reminders, clock)

    override var phase: LoanDetailPhase by mutableStateOf(LoanDetailPhase.Viewing)
        private set

    override var current: Loan by mutableStateOf(loan)
        private set

    override var failure: String by mutableStateOf("")
        private set

    override fun isVisible(node: LoanDetailNode): Boolean =
        when (node) {
            LoanDetailNode.ThingText,
            LoanDetailNode.FriendText,
            LoanDetailNode.LentText,
            LoanDetailNode.DueText,
            LoanDetailNode.StatusText,
            -> true
            LoanDetailNode.NoteText -> current.note != null
            LoanDetailNode.ReturnButton, LoanDetailNode.LostButton -> phase == LoanDetailPhase.Viewing
            LoanDetailNode.SavingBusy -> phase == LoanDetailPhase.Saving
            LoanDetailNode.SaveError -> failure == LendLoansError.SaveFailed.id
            LoanDetailNode.ClosedNote -> failure == LendLoansError.NotOnLoan.id
            LoanDetailNode.UncertainNote -> failure == LendLoansError.SaveUncertain.id
            LoanDetailNode.ReminderNote -> failure == LendLoansError.ReminderFailed.id
            LoanDetailNode.CloseDetail -> phase != LoanDetailPhase.Saving
        }

    override fun isEnabled(node: LoanDetailNode): Boolean = true

    override suspend fun start() {
        phase = LoanDetailPhase.Viewing
    }

    override suspend fun send(event: LoanDetailEvent) {
        when (phase) {
            LoanDetailPhase.Viewing ->
                when (event) {
                    is LoanDetailEvent.ReturnTapped -> change { returnLoan(current) }
                    is LoanDetailEvent.LostTapped -> change { loseLoan(current) }
                    is LoanDetailEvent.CloseTapped -> close()
                    else -> Unit
                }
            LoanDetailPhase.Saving ->
                when (event) {
                    is LoanDetailEvent.Done -> {
                        phase = LoanDetailPhase.Closed
                        navigate(LendLoansRoute.BackToList)
                    }
                    is LoanDetailEvent.ChangeFailed -> {
                        failure = event.error
                        val retryable = event.error == LendLoansError.SaveFailed.id || event.error == LendLoansError.NotOnLoan.id
                        phase = if (retryable) LoanDetailPhase.Viewing else LoanDetailPhase.Settled
                    }
                    else -> Unit
                }
            LoanDetailPhase.Settled ->
                when (event) {
                    is LoanDetailEvent.CloseTapped -> close()
                    else -> Unit
                }
            LoanDetailPhase.Closed -> Unit
        }
    }

    /** Stores the change [run] makes, then handles how it ended. */
    private suspend fun change(run: suspend () -> Loan) {
        failure = ""
        phase = LoanDetailPhase.Saving
        val result =
            try {
                LoanDetailEvent.Done(run())
            } catch (e: LendLoansException) {
                LoanDetailEvent.ChangeFailed(e.error.id)
            }
        send(result)
    }

    /** Goes back to the list, which reloads. */
    private suspend fun close() {
        phase = LoanDetailPhase.Closed
        navigate(LendLoansRoute.BackToList)
    }
}
