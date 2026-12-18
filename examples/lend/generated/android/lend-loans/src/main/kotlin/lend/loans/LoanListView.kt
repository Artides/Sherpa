// Generated lend.loans/screenView/LoanList from lend.loans@0.1.0 key dfc62365d24a by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/**
 * The view of LoanList, with 6 top-level nodes. Each node carries
 * its ID as its test tag: [LoanListNode.id].
 */
@Composable
public fun LoanListView(
    model: LoanListModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    Column(
        modifier = modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(text = LendLoansStrings.loansTitle, style = MaterialTheme.typography.headlineSmall)
        if (model.isVisible(LoanListNode.Busy)) {
            val label = LendLoansStrings.loading
            CircularProgressIndicator(
                modifier = Modifier.testTag(LoanListNode.Busy.id).semantics { contentDescription = label },
            )
        }
        if (model.isVisible(LoanListNode.LoadError)) {
            Column(
                modifier = Modifier.testTag(LoanListNode.LoadError.id),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(text = LendLoansStrings.loadFailed, color = MaterialTheme.colorScheme.error)
                if (model.isVisible(LoanListNode.RetryButton)) {
                    Button(
                        onClick = { scope.sendNow { model.send(LoanListEvent.RetryTapped) } },
                        enabled = model.isEnabled(LoanListNode.RetryButton),
                        modifier = Modifier.testTag(LoanListNode.RetryButton.id),
                    ) {
                        Text(text = LendLoansStrings.retry)
                    }
                }
            }
        }
        if (model.isVisible(LoanListNode.NoLoans)) {
            Text(
                text = LendLoansStrings.noLoans,
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.testTag(LoanListNode.NoLoans.id),
            )
        }
        if (model.isVisible(LoanListNode.LoanRows)) {
            LazyColumn(
                modifier = Modifier.weight(1f).fillMaxWidth().testTag(LoanListNode.LoanRows.id),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(model.loans, key = { it.id }) { loan ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = LendLoansStrings.loanRow(thing = loan.thing, friend = loan.friend.name),
                            style = MaterialTheme.typography.bodyLarge,
                            modifier = Modifier.weight(1f).testTag(LoanListNode.LoanRow.id),
                        )
                        if (model.isDue(loan)) {
                            LendLoansHookEffect(
                                hook = LendLoansHooks.dueBadgeStyle,
                                context =
                                    LendLoansHookContext(
                                        hook = DUE_BADGE_HOOK,
                                        screen = SCREEN,
                                        node = LoanListNode.DueBadge.id,
                                        moment = null,
                                    ),
                            )
                            Text(
                                text = LendLoansStrings.dueBadge,
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.error,
                                modifier = Modifier.testTag(LoanListNode.DueBadge.id),
                            )
                        }
                        TextButton(
                            onClick = { scope.sendNow { model.send(LoanListEvent.OpenTapped(loan)) } },
                            enabled = model.isEnabled(LoanListNode.OpenLoanButton),
                            modifier = Modifier.testTag(LoanListNode.OpenLoanButton.id),
                        ) {
                            Text(text = LendLoansStrings.open)
                        }
                    }
                }
            }
        }
        if (model.isVisible(LoanListNode.NewLoanButton)) {
            Button(
                onClick = { scope.sendNow { model.send(LoanListEvent.NewTapped) } },
                enabled = model.isEnabled(LoanListNode.NewLoanButton),
                modifier = Modifier.fillMaxWidth().testTag(LoanListNode.NewLoanButton.id),
            ) {
                Text(text = LendLoansStrings.newLoan)
            }
        }
        if (model.isVisible(LoanListNode.FriendsButton)) {
            TextButton(
                onClick = { scope.sendNow { model.send(LoanListEvent.FriendsTapped) } },
                enabled = model.isEnabled(LoanListNode.FriendsButton),
                modifier = Modifier.testTag(LoanListNode.FriendsButton.id),
            ) {
                Text(text = LendLoansStrings.friends)
            }
        }
    }
}

/** The screen's ID in the IR, as its hooks are told. */
private const val SCREEN = "LoanList"

/** The ID of the due badge's hook in the IR. */
private const val DUE_BADGE_HOOK = "dueBadgeStyle"

/** Runs [handle] at once, on the caller's thread until it first suspends. */
private fun CoroutineScope.sendNow(handle: suspend () -> Unit) {
    launch(start = CoroutineStart.UNDISPATCHED) { handle() }
}
