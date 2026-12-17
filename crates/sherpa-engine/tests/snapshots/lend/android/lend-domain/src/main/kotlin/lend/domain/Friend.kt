// sherpa: generated lend.domain/type/Friend from lend.domain@0.1.0 key 2b95f36f247b by android@1.0.0. Do not edit.
package lend.domain

import kotlinx.serialization.Serializable
import sherpa.runtime.*

/** Someone things are lent to. */
@Serializable
public data class Friend(
    /** How the store finds the friend again; empty for a friend not yet saved. */
    public val id: String,
    /** The friend's name, as picked from contacts or typed. */
    public val name: String,
    /** An opaque reference to the contact the name was picked from. */
    public val contact: String? = null,
) {
    /** The value that identifies it. */
    public val identity: String
        get() = id
}
