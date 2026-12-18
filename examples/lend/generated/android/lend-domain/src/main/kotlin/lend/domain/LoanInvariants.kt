// Generated lend.domain/invariants/Loan from lend.domain@0.1.0 key bc2c81a8d342 by android@1.0.0. Do not edit.
package lend.domain

import app.runtime.*
import java.time.Duration

/**
 * The ID of the first invariant of Loan that does not hold, in the order the IR declares
 * them; null when every one holds.
 * - thingNamed: What was lent is not blank and at most 80 characters (G-1).
 * - noteShort: A note has at most 280 characters (G-3).
 * - dueAfterLent: The due date is not before the lent date and at most 365 days after it (G-4).
 */
public fun Loan.brokenInvariant(): String? {
    val noteText = note.orEmpty()
    return when {
        thing.isBlank() || thing.codePointCount(0, thing.length) > 80 -> "thingNamed"
        noteText.codePointCount(0, noteText.length) > 280 -> "noteShort"
        dueOn.isBefore(lentOn) || Duration.between(lentOn, dueOn) > LONGEST_LOAN -> "dueAfterLent"
        else -> null
    }
}

/** The longest time a loan may run: 365 days. */
private val LONGEST_LOAN: Duration = Duration.ofHours(8760)
