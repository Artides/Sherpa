// sherpa: generated lend.domain/type/Loan from lend.domain@0.1.0 key 609781f58d19 by android@1.0.0. Do not edit.
package lend.domain

import kotlinx.serialization.Serializable
import sherpa.runtime.*

/** A thing lent to a friend. */
@Serializable
public data class Loan(
    /** How the store finds the loan again; empty for a loan not yet saved. */
    public val id: String,
    /** What was lent, in the user's words. */
    public val thing: String,
    /** Who has the thing. */
    public val friend: Friend,
    /** When the thing was lent. */
    public val lentOn: Timestamp,
    /** When the thing is due back. */
    public val dueOn: Timestamp,
    /** Where the loan is in its life. */
    public val status: LoanStatus,
    /** Anything the user adds about the loan. */
    public val note: String? = null,
) {
    /** The value that identifies it. */
    public val identity: String
        get() = id
}
