// sherpa: generated lend.contacts/fake from lend.contacts@0.1.0 key 9659b21510eb by android@1.0.0. Do not edit.
package lend.contacts

import kotlinx.serialization.json.JsonElement
import sherpa.runtime.*
import sherpa.runtime.testing.Answer
import sherpa.runtime.testing.Script

/**
 * lend.contacts answered by a scenario's script: each call takes the answer the vectors recorded
 * for it, under the alias the feature gives the port.
 */
public class FakeLendContactsPort(private val script: Script, private val alias: String) : LendContactsPort {
    override suspend fun pick(): Picked {
        val arguments = emptyMap<String, JsonElement>()
        return when (val answer = script.answer(alias + ".pick", arguments)) {
            is Answer.Returns -> Wire.decode<Picked>(answer.value)
            is Answer.Fails -> throw LendContactsException(raised("pick", answer.error))
        }
    }

    private fun raised(operation: String, id: String): LendContactsError =
        LendContactsError.of(id) ?: throw AssertionError("sherpa: $operation of lend.contacts does not raise $id")
}
