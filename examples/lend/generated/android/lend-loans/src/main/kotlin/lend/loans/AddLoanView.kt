// Generated lend.loans/screenView/AddLoan from lend.loans@0.1.0 key c97d3149b859 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/**
 * The view of AddLoan, with 15 top-level nodes. Each node carries
 * its ID as its test tag: [AddLoanNode.id].
 */
@Composable
public fun AddLoanView(
    model: AddLoanModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    Column(
        modifier = modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(text = LendLoansStrings.newLoanTitle, style = MaterialTheme.typography.headlineSmall)
        if (model.isVisible(AddLoanNode.FriendsBusy)) {
            val label = LendLoansStrings.loading
            CircularProgressIndicator(
                modifier = Modifier.testTag(AddLoanNode.FriendsBusy.id).semantics { contentDescription = label },
            )
        }
        if (model.isVisible(AddLoanNode.AddFriendFirst)) {
            Text(text = LendLoansStrings.addFriendFirst, modifier = Modifier.testTag(AddLoanNode.AddFriendFirst.id))
        }
        if (model.isVisible(AddLoanNode.ThingInput)) {
            OutlinedTextField(
                value = model.thing,
                onValueChange = { value -> scope.sendNow { model.send(AddLoanEvent.ThingChanged(value)) } },
                label = { Text(text = LendLoansStrings.thingLabel) },
                singleLine = true,
                enabled = model.isEnabled(AddLoanNode.ThingInput),
                isError = model.thingRefused,
                supportingText =
                    if (model.thingRefused) {
                        { Text(text = LendLoansStrings.thingMissing) }
                    } else {
                        null
                    },
                modifier = Modifier.fillMaxWidth().testTag(AddLoanNode.ThingInput.id),
            )
        }
        if (model.isVisible(AddLoanNode.FriendRows)) {
            LazyColumn(
                modifier = Modifier.fillMaxWidth().heightIn(max = 240.dp).testTag(AddLoanNode.FriendRows.id),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(model.friends, key = { it.id }) { one ->
                    val label = LendLoansStrings.pickFriendLabel(name = one.name)
                    OutlinedButton(
                        onClick = { scope.sendNow { model.send(AddLoanEvent.FriendPicked(one)) } },
                        enabled = model.isEnabled(AddLoanNode.PickFriend),
                        modifier =
                            Modifier
                                .fillMaxWidth()
                                .testTag(AddLoanNode.PickFriend.id)
                                .semantics { contentDescription = label },
                    ) {
                        Text(text = LendLoansStrings.pickFriend)
                    }
                }
            }
        }
        if (model.isVisible(AddLoanNode.ChosenText)) {
            Text(
                text = model.friend.name,
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.testTag(AddLoanNode.ChosenText.id),
            )
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (model.isVisible(AddLoanNode.DueText)) {
                Text(
                    text = LendLoansStrings.dueIn(days = model.dueDays.toString()),
                    modifier = Modifier.weight(1f).testTag(AddLoanNode.DueText.id),
                )
            }
            if (model.isVisible(AddLoanNode.SoonerButton)) {
                TextButton(
                    onClick = { scope.sendNow { model.send(AddLoanEvent.SoonerTapped) } },
                    enabled = model.isEnabled(AddLoanNode.SoonerButton),
                    modifier = Modifier.testTag(AddLoanNode.SoonerButton.id),
                ) {
                    Text(text = LendLoansStrings.sooner)
                }
            }
            if (model.isVisible(AddLoanNode.LaterButton)) {
                TextButton(
                    onClick = { scope.sendNow { model.send(AddLoanEvent.LaterTapped) } },
                    enabled = model.isEnabled(AddLoanNode.LaterButton),
                    modifier = Modifier.testTag(AddLoanNode.LaterButton.id),
                ) {
                    Text(text = LendLoansStrings.later)
                }
            }
        }
        if (model.isVisible(AddLoanNode.SaveLoan)) {
            Button(
                onClick = { scope.sendNow { model.send(AddLoanEvent.SaveTapped) } },
                enabled = model.isEnabled(AddLoanNode.SaveLoan),
                modifier = Modifier.fillMaxWidth().testTag(AddLoanNode.SaveLoan.id),
            ) {
                Text(text = LendLoansStrings.save)
            }
        }
        if (model.isVisible(AddLoanNode.SavingBusy)) {
            val label = LendLoansStrings.saving
            CircularProgressIndicator(
                modifier = Modifier.testTag(AddLoanNode.SavingBusy.id).semantics { contentDescription = label },
            )
        }
        if (model.isVisible(AddLoanNode.SaveError)) {
            Text(
                text = LendLoansStrings.saveFailed,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.testTag(AddLoanNode.SaveError.id).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        if (model.isVisible(AddLoanNode.UncertainNote)) {
            Text(text = LendLoansStrings.saveUncertain, modifier = Modifier.testTag(AddLoanNode.UncertainNote.id))
        }
        if (model.isVisible(AddLoanNode.ReminderNote)) {
            Text(text = LendLoansStrings.reminderFailed, modifier = Modifier.testTag(AddLoanNode.ReminderNote.id))
        }
        if (model.isVisible(AddLoanNode.FriendsError)) {
            Text(
                text = LendLoansStrings.loadFailed,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.testTag(AddLoanNode.FriendsError.id),
            )
        }
        if (model.isVisible(AddLoanNode.CloseForm)) {
            TextButton(
                onClick = { scope.sendNow { model.send(AddLoanEvent.CloseTapped) } },
                enabled = model.isEnabled(AddLoanNode.CloseForm),
                modifier = Modifier.testTag(AddLoanNode.CloseForm.id),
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
