// sherpa: generated lend.loan-store/port from lend.loan-store@0.1.0 key c2b53d707a3f by android@1.0.0. Do not edit.
package lend.loanstore

import lend.domain.*
import sherpa.runtime.*

/** The errors of lend.loan-store. [id] is the error's ID in the IR. */
public enum class LendLoanStoreError(public val id: String) {
    /** The store could not be read or written; nothing changed. */
    Unavailable("Unavailable"),
    /** The store did not answer in time; the loan may or may not be stored. */
    TimedOut("TimedOut"),
    ;

    public companion object {
        /** The error whose ID is [id]; null when lend.loan-store has none. */
        public fun of(id: String): LendLoanStoreError? = entries.firstOrNull { it.id == id }
    }
}

/** An error of [LendLoanStorePort], raised by one of its calls. */
public class LendLoanStoreException(public val error: LendLoanStoreError) : Exception(error.id)

/**
 * Keeps the loans and the friends on this device.
 *
 * A call raises an error of the IR as a [LendLoanStoreException] holding it.
 */
public interface LendLoanStorePort {
    /**
     * Gives every stored loan.
     *
     * Raises [LendLoanStoreError.Unavailable], with effect none.
     */
    public suspend fun listLoans(): List<Loan>

    /**
     * Stores a loan; a loan with an empty ID is new and gets one.
     *
     * Raises [LendLoanStoreError.Unavailable], with effect none.
     * Raises [LendLoanStoreError.TimedOut], with effect unknown.
     */
    public suspend fun saveLoan(loan: Loan): Loan

    /**
     * Gives every stored friend.
     *
     * Raises [LendLoanStoreError.Unavailable], with effect none.
     */
    public suspend fun listFriends(): List<Friend>

    /**
     * Stores a friend; a friend with an empty ID is new and gets one.
     *
     * Raises [LendLoanStoreError.Unavailable], with effect none.
     */
    public suspend fun saveFriend(friend: Friend): Friend
}
