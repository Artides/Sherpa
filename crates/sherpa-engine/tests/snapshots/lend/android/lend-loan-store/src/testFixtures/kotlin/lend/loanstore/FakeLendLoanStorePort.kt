// sherpa: generated lend.loan-store/fake from lend.loan-store@0.1.0 key ad31b8d0345e by android@1.0.0. Do not edit.
package lend.loanstore

import kotlinx.serialization.json.JsonElement
import lend.domain.*
import sherpa.runtime.*
import sherpa.runtime.testing.Answer
import sherpa.runtime.testing.Script

/**
 * lend.loan-store answered by a scenario's script: each call takes the answer the vectors recorded
 * for it, under the alias the feature gives the port.
 */
public class FakeLendLoanStorePort(private val script: Script, private val alias: String) : LendLoanStorePort {
    override suspend fun listLoans(): List<Loan> {
        val arguments = emptyMap<String, JsonElement>()
        return when (val answer = script.answer(alias + ".listLoans", arguments)) {
            is Answer.Returns -> Wire.decode<List<Loan>>(answer.value)
            is Answer.Fails -> throw LendLoanStoreException(raised("listLoans", answer.error))
        }
    }

    override suspend fun saveLoan(loan: Loan): Loan {
        val arguments =
            mapOf(
                "loan" to Wire.json(loan),
            )
        return when (val answer = script.answer(alias + ".saveLoan", arguments)) {
            is Answer.Returns -> Wire.decode<Loan>(answer.value)
            is Answer.Fails -> throw LendLoanStoreException(raised("saveLoan", answer.error))
        }
    }

    override suspend fun listFriends(): List<Friend> {
        val arguments = emptyMap<String, JsonElement>()
        return when (val answer = script.answer(alias + ".listFriends", arguments)) {
            is Answer.Returns -> Wire.decode<List<Friend>>(answer.value)
            is Answer.Fails -> throw LendLoanStoreException(raised("listFriends", answer.error))
        }
    }

    override suspend fun saveFriend(friend: Friend): Friend {
        val arguments =
            mapOf(
                "friend" to Wire.json(friend),
            )
        return when (val answer = script.answer(alias + ".saveFriend", arguments)) {
            is Answer.Returns -> Wire.decode<Friend>(answer.value)
            is Answer.Fails -> throw LendLoanStoreException(raised("saveFriend", answer.error))
        }
    }

    private fun raised(operation: String, id: String): LendLoanStoreError =
        LendLoanStoreError.of(id) ?: throw AssertionError("sherpa: $operation of lend.loan-store does not raise $id")
}
