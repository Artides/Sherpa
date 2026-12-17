package lend.domain

import app.runtime.*

/**
 * The ID of the first invariant of Loan that does not hold, in the order the IR declares
 * them; null when every one holds.
 * - thingNamed: What was lent is not blank and at most 80 characters (G-1).
 * - noteShort: A note has at most 280 characters (G-3).
 * - dueAfterLent: The due date is not before the lent date and at most 365 days after it (G-4).
 */
public fun Loan.brokenInvariant(): String? = TODO("not implemented: generated stub")
