// Generated lend.domain/invariants/Friend from lend.domain@0.1.0 key ed3f6ac3412f by android@1.0.0. Do not edit.
package lend.domain

import app.runtime.*

/**
 * The ID of the first invariant of Friend that does not hold, in the order the IR declares
 * them; null when every one holds.
 * - nameShort: A friend's name is not blank and at most 60 characters (G-2).
 */
public fun Friend.brokenInvariant(): String? =
    when {
        name.isBlank() || name.codePointCount(0, name.length) > 60 -> "nameShort"
        else -> null
    }
