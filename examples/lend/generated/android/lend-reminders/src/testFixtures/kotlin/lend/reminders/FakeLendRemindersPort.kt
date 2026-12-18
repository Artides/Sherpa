// Generated lend.reminders/fake from lend.reminders@0.1.0 key 9d6d57e72c62 by android@1.0.0. Do not edit.
package lend.reminders

import kotlinx.serialization.json.JsonElement
import lend.domain.*
import app.runtime.*
import app.runtime.testing.Answer
import app.runtime.testing.Script

/**
 * lend.reminders answered by a scenario's script: each call takes the answer the vectors recorded
 * for it, under the alias the feature gives the port.
 */
public class FakeLendRemindersPort(private val script: Script, private val alias: String) : LendRemindersPort {
    override suspend fun schedule(loan: Loan): Boolean {
        val arguments =
            mapOf(
                "loan" to Wire.json(loan),
            )
        return when (val answer = script.answer(alias + ".schedule", arguments)) {
            is Answer.Returns -> Wire.decode<Boolean>(answer.value)
            is Answer.Fails -> throw LendRemindersException(raised("schedule", answer.error))
        }
    }

    override suspend fun cancel(loanId: String): Unit {
        val arguments =
            mapOf(
                "loanId" to Wire.json(loanId),
            )
        return when (val answer = script.answer(alias + ".cancel", arguments)) {
            is Answer.Returns -> Unit
            is Answer.Fails -> throw LendRemindersException(raised("cancel", answer.error))
        }
    }

    private fun raised(operation: String, id: String): LendRemindersError =
        LendRemindersError.of(id) ?: throw AssertionError("$operation of lend.reminders does not raise $id")
}
