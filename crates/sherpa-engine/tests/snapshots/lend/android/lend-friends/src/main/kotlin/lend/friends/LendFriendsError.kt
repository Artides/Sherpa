// sherpa: generated lend.friends/featureErrors from lend.friends@0.1.0 key 4cd4800a3ada by android@1.0.0. Do not edit.
package lend.friends

/**
 * The errors of lend.friends, as its use cases raise them. [id] is the error's ID in the IR.
 *
 * @property handling How the person deals with it: `retry`, `correct` or `acknowledge`.
 * @property surface Where it is shown: `blocking`, `notice` or `field`.
 * @property message The key of the text the person reads.
 */
public enum class LendFriendsError(
    public val id: String,
    public val handling: String,
    public val surface: String,
    public val message: String,
) {
    /** The store could not be read. */
    LoadFailed("LoadFailed", "retry", "blocking", "loadFailed"),
    /** The user refused access to contacts; the name is typed instead. */
    ContactsDenied("ContactsDenied", "correct", "notice", "typeInstead"),
    /** The user closed the picker; the name can be typed instead. */
    PickCancelled("PickCancelled", "correct", "notice", "typeInstead"),
    /** The name is blank or longer than 60 characters. */
    InvalidName("InvalidName", "correct", "field", "nameInvalid"),
    /** Another friend has the same name, ignoring case. */
    DuplicateName("DuplicateName", "correct", "field", "nameTaken"),
    /** The store refused the save; nothing changed. */
    SaveFailed("SaveFailed", "retry", "notice", "saveFailed"),
    ;

    public companion object {
        /** The error whose ID is [id]; null when lend.friends has none. */
        public fun of(id: String): LendFriendsError? = entries.firstOrNull { it.id == id }
    }
}

/** An error of lend.friends, raised by one of its use cases. */
public class LendFriendsException(public val error: LendFriendsError) : Exception(error.id)
