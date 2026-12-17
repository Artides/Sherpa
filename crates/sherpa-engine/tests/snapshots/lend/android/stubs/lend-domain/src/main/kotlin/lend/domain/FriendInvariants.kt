package lend.domain

import app.runtime.*

/**
 * The ID of the first invariant of Friend that does not hold, in the order the IR declares
 * them; null when every one holds.
 * - nameShort: A friend's name is not blank and at most 60 characters (G-2).
 */
public fun Friend.brokenInvariant(): String? = TODO("not implemented: generated stub")
