// sherpa: generated lend.friends/strings from lend.friends@0.1.0 key 1d5bdec43976 by android@1.0.0. Do not edit.
package lend.friends

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource

/** The texts of lend.friends, by key. The words are in the string resources of each language. */
public object LendFriendsStrings {
    /** Adds a friend. */
    public val addFriend: String
        @Composable get() = stringResource(R.string.lend_friends_addFriend)

    /** Title of the add-friend screen. */
    public val addFriendTitle: String
        @Composable get() = stringResource(R.string.lend_friends_addFriendTitle)

    /** Closes a screen. */
    public val close: String
        @Composable get() = stringResource(R.string.lend_friends_close)

    /** Title of the friend list. */
    public val friendsTitle: String
        @Composable get() = stringResource(R.string.lend_friends_friendsTitle)

    /** Shown when the store could not be read. */
    public val loadFailed: String
        @Composable get() = stringResource(R.string.lend_friends_loadFailed)

    /** Read aloud while something loads. */
    public val loading: String
        @Composable get() = stringResource(R.string.lend_friends_loading)

    /** Shown when a name is blank or longer than 60 characters. */
    public val nameInvalid: String
        @Composable get() = stringResource(R.string.lend_friends_nameInvalid)

    /** Label of the field for a friend's name. */
    public val nameLabel: String
        @Composable get() = stringResource(R.string.lend_friends_nameLabel)

    /** Shown when another friend has the same name. */
    public val nameTaken: String
        @Composable get() = stringResource(R.string.lend_friends_nameTaken)

    /** Tries again. */
    public val retry: String
        @Composable get() = stringResource(R.string.lend_friends_retry)

    /** Saves the friend. */
    public val save: String
        @Composable get() = stringResource(R.string.lend_friends_save)

    /** Shown when a save failed and nothing changed. */
    public val saveFailed: String
        @Composable get() = stringResource(R.string.lend_friends_saveFailed)

    /** Read aloud while a friend is stored. */
    public val saving: String
        @Composable get() = stringResource(R.string.lend_friends_saving)

    /** Shown when no contact was picked; the name can be typed. */
    public val typeInstead: String
        @Composable get() = stringResource(R.string.lend_friends_typeInstead)
}
