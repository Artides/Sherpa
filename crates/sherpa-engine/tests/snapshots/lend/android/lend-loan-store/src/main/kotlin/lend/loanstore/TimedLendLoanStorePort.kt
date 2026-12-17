// sherpa: generated lend.loan-store/timed from lend.loan-store@0.1.0 key 907618c9eb46 by android@1.0.0. Do not edit.
package lend.loanstore

import lend.domain.*
import sherpa.runtime.*

/**
 * lend.loan-store with the time limits of the IR: a call that takes longer than its limit
 * raises the error the IR names for it.
 */
public class TimedLendLoanStorePort(private val wrapped: LendLoanStorePort) : LendLoanStorePort {
    override suspend fun listLoans(): List<Loan> =
        withTimeLimit(5000L, { LendLoanStoreException(LendLoanStoreError.Unavailable) }) {
            wrapped.listLoans()
        }

    override suspend fun saveLoan(loan: Loan): Loan =
        withTimeLimit(5000L, { LendLoanStoreException(LendLoanStoreError.TimedOut) }) {
            wrapped.saveLoan(loan)
        }

    override suspend fun listFriends(): List<Friend> =
        withTimeLimit(5000L, { LendLoanStoreException(LendLoanStoreError.Unavailable) }) {
            wrapped.listFriends()
        }

    override suspend fun saveFriend(friend: Friend): Friend =
        withTimeLimit(5000L, { LendLoanStoreException(LendLoanStoreError.Unavailable) }) {
            wrapped.saveFriend(friend)
        }
}
