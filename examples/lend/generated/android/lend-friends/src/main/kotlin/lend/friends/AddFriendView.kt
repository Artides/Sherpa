// Generated lend.friends/screenView/AddFriend from lend.friends@0.1.0 key fda80f7db7f3 by android@1.0.0. Do not edit.
package lend.friends

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/**
 * The view of AddFriend, with 7 top-level nodes. Each node carries
 * its ID as its test tag: [AddFriendNode.id].
 */
@Composable
public fun AddFriendView(
    model: AddFriendModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    Column(
        modifier = modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(text = LendFriendsStrings.addFriendTitle, style = MaterialTheme.typography.headlineSmall)
        if (model.isVisible(AddFriendNode.TypeNote)) {
            Text(
                text = LendFriendsStrings.typeInstead,
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.testTag(AddFriendNode.TypeNote.id),
            )
        }
        if (model.isVisible(AddFriendNode.NameInput)) {
            OutlinedTextField(
                value = model.name,
                onValueChange = { value -> scope.sendNow { model.send(AddFriendEvent.NameChanged(value)) } },
                label = { Text(text = LendFriendsStrings.nameLabel) },
                singleLine = true,
                enabled = model.isEnabled(AddFriendNode.NameInput),
                isError = model.nameRefused,
                supportingText =
                    if (model.nameRefused) {
                        { Text(text = LendFriendsStrings.nameTaken) }
                    } else {
                        null
                    },
                modifier = Modifier.fillMaxWidth().testTag(AddFriendNode.NameInput.id),
            )
        }
        if (model.isVisible(AddFriendNode.SaveFriend)) {
            Button(
                onClick = { scope.sendNow { model.send(AddFriendEvent.SaveTapped) } },
                enabled = model.isEnabled(AddFriendNode.SaveFriend),
                modifier = Modifier.fillMaxWidth().testTag(AddFriendNode.SaveFriend.id),
            ) {
                Text(text = LendFriendsStrings.save)
            }
        }
        if (model.isVisible(AddFriendNode.SavingBusy)) {
            val label = LendFriendsStrings.saving
            CircularProgressIndicator(
                modifier = Modifier.testTag(AddFriendNode.SavingBusy.id).semantics { contentDescription = label },
            )
        }
        if (model.isVisible(AddFriendNode.InvalidNote)) {
            Text(
                text = LendFriendsStrings.nameInvalid,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.testTag(AddFriendNode.InvalidNote.id),
            )
        }
        if (model.isVisible(AddFriendNode.SaveError)) {
            Text(
                text = LendFriendsStrings.saveFailed,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.testTag(AddFriendNode.SaveError.id).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        if (model.isVisible(AddFriendNode.CloseAdd)) {
            TextButton(
                onClick = { scope.sendNow { model.send(AddFriendEvent.CloseTapped) } },
                enabled = model.isEnabled(AddFriendNode.CloseAdd),
                modifier = Modifier.testTag(AddFriendNode.CloseAdd.id),
            ) {
                Text(text = LendFriendsStrings.close)
            }
        }
    }
}

/** Runs [handle] at once, on the caller's thread until it first suspends. */
private fun CoroutineScope.sendNow(handle: suspend () -> Unit) {
    launch(start = CoroutineStart.UNDISPATCHED) { handle() }
}
