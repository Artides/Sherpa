// sherpa: generated lend.domain/type/LoanStatus from lend.domain@0.1.0 key 7f3728d6b9c0 by android@1.0.0. Do not edit.
package lend.domain

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import sherpa.runtime.*

/** Where a loan is in its life. */
@Serializable
public enum class LoanStatus(public val id: String) {
    /** The thing is out and not yet due. */
    @SerialName("lent")
    Lent("lent"),
    /** The due date has come. */
    @SerialName("due")
    Due("due"),
    /** The thing came back. */
    @SerialName("returned")
    Returned("returned"),
    /** The thing is not coming back. */
    @SerialName("lost")
    Lost("lost"),
}
