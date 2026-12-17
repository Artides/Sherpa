// Generated lend.domain/domainError/InvalidLoan from lend.domain@0.1.0 key 1c5cf6d497fe by android@1.0.0. Do not edit.
package lend.domain

import app.runtime.*

/** A loan that breaks one of its rules. */
public data class InvalidLoan(
    /** The ID of the invariant that does not hold. */
    public val invariant: String,
) : Exception("InvalidLoan")
