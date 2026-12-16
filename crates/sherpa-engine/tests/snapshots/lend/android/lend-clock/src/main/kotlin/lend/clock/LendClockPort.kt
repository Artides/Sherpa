// sherpa: generated lend.clock/port from lend.clock@0.1.0 key a91bdd5d1118 by android@1.0.0. Do not edit.
package lend.clock

import sherpa.runtime.*

/** The errors of lend.clock. [id] is the error's ID in the IR. */
public enum class LendClockError(public val id: String) {
    /** The time could not be read. */
    Unavailable("Unavailable"),
    ;

    public companion object {
        /** The error whose ID is [id]; null when lend.clock has none. */
        public fun of(id: String): LendClockError? = entries.firstOrNull { it.id == id }
    }
}

/** An error of [LendClockPort], raised by one of its calls. */
public class LendClockException(public val error: LendClockError) : Exception(error.id)

/**
 * Gives the current time, so the core never reads a clock itself.
 *
 * A call raises an error of the IR as a [LendClockException] holding it.
 */
public interface LendClockPort {
    /**
     * Gives the current time in UTC.
     *
     * Raises [LendClockError.Unavailable], with effect none.
     */
    public suspend fun now(): Timestamp
}
