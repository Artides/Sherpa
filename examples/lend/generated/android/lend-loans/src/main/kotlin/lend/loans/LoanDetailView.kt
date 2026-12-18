// Generated lend.loans/screenView/LoanDetail from lend.loans@0.1.0 key 7e2a928c6168 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.runtime.Wire
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/**
 * The view of LoanDetail, with 14 top-level nodes. Each node carries
 * its ID as its test tag: [LoanDetailNode.id].
 */
@Composable
public fun LoanDetailView(
    model: LoanDetailModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val loan = model.current
    Column(
        modifier = modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(text = LendLoansStrings.loanTitle, style = MaterialTheme.typography.headlineSmall)
        if (model.isVisible(LoanDetailNode.ThingText)) {
            Text(
                text = loan.thing,
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.testTag(LoanDetailNode.ThingText.id),
            )
        }
        if (model.isVisible(LoanDetailNode.FriendText)) {
            Text(
                text = loan.friend.name,
                style = MaterialTheme.typography.bodyLarge,
                modifier = Modifier.testTag(LoanDetailNode.FriendText.id),
            )
        }
        if (model.isVisible(LoanDetailNode.LentText)) {
            Text(
                text = LendLoansStrings.lentOn(date = Wire.text(loan.lentOn)),
                modifier = Modifier.testTag(LoanDetailNode.LentText.id),
            )
        }
        if (model.isVisible(LoanDetailNode.DueText)) {
            Text(
                text = LendLoansStrings.dueOn(date = Wire.text(loan.dueOn)),
                modifier = Modifier.testTag(LoanDetailNode.DueText.id),
            )
        }
        if (model.isVisible(LoanDetailNode.StatusText)) {
            Text(
                text = LendLoansStrings.status(status = loan.status.id),
                modifier = Modifier.testTag(LoanDetailNode.StatusText.id),
            )
        }
        if (model.isVisible(LoanDetailNode.NoteText)) {
            Text(
                text = loan.note.orEmpty(),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.testTag(LoanDetailNode.NoteText.id),
            )
        }
        if (model.isVisible(LoanDetailNode.ReturnButton)) {
            Button(
                onClick = { scope.sendNow { model.send(LoanDetailEvent.ReturnTapped) } },
                enabled = model.isEnabled(LoanDetailNode.ReturnButton),
                modifier = Modifier.fillMaxWidth().testTag(LoanDetailNode.ReturnButton.id),
            ) {
                Text(text = LendLoansStrings.markReturned)
            }
        }
        if (model.isVisible(LoanDetailNode.LostButton)) {
            OutlinedButton(
                onClick = { scope.sendNow { model.send(LoanDetailEvent.LostTapped) } },
                enabled = model.isEnabled(LoanDetailNode.LostButton),
                colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                modifier = Modifier.fillMaxWidth().testTag(LoanDetailNode.LostButton.id),
            ) {
                Text(text = LendLoansStrings.markLost)
            }
        }
        if (model.isVisible(LoanDetailNode.SavingBusy)) {
            val label = LendLoansStrings.saving
            CircularProgressIndicator(
                modifier = Modifier.testTag(LoanDetailNode.SavingBusy.id).semantics { contentDescription = label },
            )
        }
        if (model.isVisible(LoanDetailNode.SaveError)) {
            Text(
                text = LendLoansStrings.saveFailed,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.testTag(LoanDetailNode.SaveError.id).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        if (model.isVisible(LoanDetailNode.ClosedNote)) {
            Text(text = LendLoansStrings.alreadyClosed, modifier = Modifier.testTag(LoanDetailNode.ClosedNote.id))
        }
        if (model.isVisible(LoanDetailNode.UncertainNote)) {
            Text(text = LendLoansStrings.saveUncertain, modifier = Modifier.testTag(LoanDetailNode.UncertainNote.id))
        }
        if (model.isVisible(LoanDetailNode.ReminderNote)) {
            Text(text = LendLoansStrings.reminderFailed, modifier = Modifier.testTag(LoanDetailNode.ReminderNote.id))
        }
        if (model.isVisible(LoanDetailNode.CloseDetail)) {
            TextButton(
                onClick = { scope.sendNow { model.send(LoanDetailEvent.CloseTapped) } },
                enabled = model.isEnabled(LoanDetailNode.CloseDetail),
                modifier = Modifier.testTag(LoanDetailNode.CloseDetail.id),
            ) {
                Text(text = LendLoansStrings.close)
            }
        }
    }
}

/** Runs [handle] at once, on the caller's thread until it first suspends. */
private fun CoroutineScope.sendNow(handle: suspend () -> Unit) {
    launch(start = CoroutineStart.UNDISPATCHED) { handle() }
}
