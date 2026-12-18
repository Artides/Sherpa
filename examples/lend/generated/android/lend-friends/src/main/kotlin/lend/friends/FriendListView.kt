// Generated lend.friends/screenView/FriendList from lend.friends@0.1.0 key 84dfe45b542d by android@1.0.0. Do not edit.
package lend.friends

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/**
 * The view of FriendList, with 4 top-level nodes. Each node carries
 * its ID as its test tag: [FriendListNode.id].
 */
@Composable
public fun FriendListView(
    model: FriendListModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    Column(
        modifier = modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(text = LendFriendsStrings.friendsTitle, style = MaterialTheme.typography.headlineSmall)
        if (model.isVisible(FriendListNode.Busy)) {
            val label = LendFriendsStrings.loading
            CircularProgressIndicator(
                modifier = Modifier.testTag(FriendListNode.Busy.id).semantics { contentDescription = label },
            )
        }
        if (model.isVisible(FriendListNode.LoadError)) {
            Column(
                modifier = Modifier.testTag(FriendListNode.LoadError.id),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(text = LendFriendsStrings.loadFailed, color = MaterialTheme.colorScheme.error)
                if (model.isVisible(FriendListNode.RetryButton)) {
                    Button(
                        onClick = { scope.sendNow { model.send(FriendListEvent.RetryTapped) } },
                        enabled = model.isEnabled(FriendListNode.RetryButton),
                        modifier = Modifier.testTag(FriendListNode.RetryButton.id),
                    ) {
                        Text(text = LendFriendsStrings.retry)
                    }
                }
            }
        }
        if (model.isVisible(FriendListNode.FriendRows)) {
            LazyColumn(
                modifier = Modifier.weight(1f).fillMaxWidth().testTag(FriendListNode.FriendRows.id),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(model.friends, key = { it.id }) { friend ->
                    Text(
                        text = friend.name,
                        style = MaterialTheme.typography.bodyLarge,
                        modifier = Modifier.fillMaxWidth().testTag(FriendListNode.FriendName.id),
                    )
                }
            }
        }
        if (model.isVisible(FriendListNode.AddFriendButton)) {
            Button(
                onClick = { scope.sendNow { model.send(FriendListEvent.AddTapped) } },
                enabled = model.isEnabled(FriendListNode.AddFriendButton),
                modifier = Modifier.fillMaxWidth().testTag(FriendListNode.AddFriendButton.id),
            ) {
                Text(text = LendFriendsStrings.addFriend)
            }
        }
    }
}

/** Runs [handle] at once, on the caller's thread until it first suspends. */
private fun CoroutineScope.sendNow(handle: suspend () -> Unit) {
    launch(start = CoroutineStart.UNDISPATCHED) { handle() }
}
