// sherpa: generated lend.contacts/portType/Picked from lend.contacts@0.1.0 key 21d65024c601 by android@1.0.0. Do not edit.
package lend.contacts

import kotlinx.serialization.Serializable
import sherpa.runtime.*

/** The one contact the user picked. */
@Serializable
public data class Picked(
    /** The contact's display name. */
    public val name: String,
    /** An opaque reference to the contact; it says nothing about the person. */
    public val reference: String,
)
