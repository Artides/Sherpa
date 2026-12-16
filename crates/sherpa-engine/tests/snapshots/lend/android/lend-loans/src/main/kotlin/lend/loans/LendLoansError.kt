// sherpa: generated lend.loans/featureErrors from lend.loans@0.1.0 key d95d1c37ce0e by android@1.0.0. Do not edit.
package lend.loans

/**
 * The errors of lend.loans, as its use cases raise them. [id] is the error's ID in the IR.
 *
 * @property handling How the person deals with it: `retry`, `correct` or `acknowledge`.
 * @property surface Where it is shown: `blocking`, `notice` or `field`.
 * @property message The key of the text the person reads.
 */
public enum class LendLoansError(
    public val id: String,
    public val handling: String,
    public val surface: String,
    public val message: String,
) {
    /** The store could not be read. */
    LoadFailed("LoadFailed", "retry", "blocking", "loadFailed"),
    /** The thing has no name or the due date is out of range. */
    InvalidLoan("InvalidLoan", "correct", "field", "thingMissing"),
    /** The store refused the save; nothing changed. */
    SaveFailed("SaveFailed", "retry", "notice", "saveFailed"),
    /** The store did not answer in time; the loan may or may not be stored. */
    SaveUncertain("SaveUncertain", "acknowledge", "blocking", "saveUncertain"),
    /** The loan was already returned or lost. */
    NotOnLoan("NotOnLoan", "acknowledge", "notice", "alreadyClosed"),
    /** The loan was saved but its reminder could not be changed. */
    ReminderFailed("ReminderFailed", "acknowledge", "notice", "reminderFailed"),
    ;

    public companion object {
        /** The error whose ID is [id]; null when lend.loans has none. */
        public fun of(id: String): LendLoansError? = entries.firstOrNull { it.id == id }
    }
}

/** An error of lend.loans, raised by one of its use cases. */
public class LendLoansException(public val error: LendLoansError) : Exception(error.id)
