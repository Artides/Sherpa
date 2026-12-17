// sherpa: generated lend.loans/strings from lend.loans@0.1.0 key 29b5e7e6a23d by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource

/** The texts of lend.loans, by key. The words are in the string resources of each language. */
public object LendLoansStrings {
    /** Shown on the lend form when no friend is saved. */
    public val addFriendFirst: String
        @Composable get() = stringResource(R.string.lend_loans_addFriendFirst)

    /** Shown when a loan was already returned or lost. */
    public val alreadyClosed: String
        @Composable get() = stringResource(R.string.lend_loans_alreadyClosed)

    /** Closes a screen. */
    public val close: String
        @Composable get() = stringResource(R.string.lend_loans_close)

    /** Marks a loan that is due. */
    public val dueBadge: String
        @Composable get() = stringResource(R.string.lend_loans_dueBadge)

    /** How many days until the thing is due. */
    @Composable
    public fun dueIn(days: String): String =
        stringResource(R.string.lend_loans_dueIn, days)

    /** The due date of a loan. */
    @Composable
    public fun dueOn(date: String): String =
        stringResource(R.string.lend_loans_dueOn, date)

    /** Opens the friends. */
    public val friends: String
        @Composable get() = stringResource(R.string.lend_loans_friends)

    /** Moves the due date a week later. */
    public val later: String
        @Composable get() = stringResource(R.string.lend_loans_later)

    /** The date a loan was made. */
    @Composable
    public fun lentOn(date: String): String =
        stringResource(R.string.lend_loans_lentOn, date)

    /** Shown when the store could not be read. */
    public val loadFailed: String
        @Composable get() = stringResource(R.string.lend_loans_loadFailed)

    /** Read aloud while something loads. */
    public val loading: String
        @Composable get() = stringResource(R.string.lend_loans_loading)

    /** One loan in the list. */
    @Composable
    public fun loanRow(thing: String, friend: String): String =
        stringResource(R.string.lend_loans_loanRow, thing, friend)

    /** Title of the loan list. */
    public val loansTitle: String
        @Composable get() = stringResource(R.string.lend_loans_loansTitle)

    /** Title of a loan's detail. */
    public val loanTitle: String
        @Composable get() = stringResource(R.string.lend_loans_loanTitle)

    /** Marks a loan lost. */
    public val markLost: String
        @Composable get() = stringResource(R.string.lend_loans_markLost)

    /** Marks a loan returned. */
    public val markReturned: String
        @Composable get() = stringResource(R.string.lend_loans_markReturned)

    /** Starts a new loan. */
    public val newLoan: String
        @Composable get() = stringResource(R.string.lend_loans_newLoan)

    /** Title of the lend form. */
    public val newLoanTitle: String
        @Composable get() = stringResource(R.string.lend_loans_newLoanTitle)

    /** Shown when nothing is lent. */
    public val noLoans: String
        @Composable get() = stringResource(R.string.lend_loans_noLoans)

    /** Opens a loan. */
    public val open: String
        @Composable get() = stringResource(R.string.lend_loans_open)

    /** Chooses a friend on the lend form. */
    public val pickFriend: String
        @Composable get() = stringResource(R.string.lend_loans_pickFriend)

    /** Read aloud for a friend on the lend form. */
    @Composable
    public fun pickFriendLabel(name: String): String =
        stringResource(R.string.lend_loans_pickFriendLabel, name)

    /** Shown when the reminder could not be changed. */
    public val reminderFailed: String
        @Composable get() = stringResource(R.string.lend_loans_reminderFailed)

    /** Tries again. */
    public val retry: String
        @Composable get() = stringResource(R.string.lend_loans_retry)

    /** Saves the loan. */
    public val save: String
        @Composable get() = stringResource(R.string.lend_loans_save)

    /** Shown when a save failed and nothing changed. */
    public val saveFailed: String
        @Composable get() = stringResource(R.string.lend_loans_saveFailed)

    /** Shown when the store did not say whether the loan was saved. */
    public val saveUncertain: String
        @Composable get() = stringResource(R.string.lend_loans_saveUncertain)

    /** Read aloud while a loan is stored. */
    public val saving: String
        @Composable get() = stringResource(R.string.lend_loans_saving)

    /** Moves the due date a week earlier. */
    public val sooner: String
        @Composable get() = stringResource(R.string.lend_loans_sooner)

    /** The status of a loan. */
    @Composable
    public fun status(status: String): String =
        stringResource(R.string.lend_loans_status, status)

    /** Label of the field for what is lent. */
    public val thingLabel: String
        @Composable get() = stringResource(R.string.lend_loans_thingLabel)

    /** Shown when what is lent has no name. */
    public val thingMissing: String
        @Composable get() = stringResource(R.string.lend_loans_thingMissing)
}
