// sherpa: generated lend.clock/fake from lend.clock@0.1.0 key 61cb0748c29f by android@1.0.0. Do not edit.
package lend.clock

import kotlinx.serialization.json.JsonElement
import sherpa.runtime.*
import sherpa.runtime.testing.Answer
import sherpa.runtime.testing.Script

/**
 * lend.clock answered by a scenario's script: each call takes the answer the vectors recorded
 * for it, under the alias the feature gives the port.
 */
public class FakeLendClockPort(private val script: Script, private val alias: String) : LendClockPort {
    override suspend fun now(): Timestamp {
        val arguments = emptyMap<String, JsonElement>()
        return when (val answer = script.answer(alias + ".now", arguments)) {
            is Answer.Returns -> Wire.decode<Timestamp>(answer.value)
            is Answer.Fails -> throw LendClockException(raised("now", answer.error))
        }
    }

    private fun raised(operation: String, id: String): LendClockError =
        LendClockError.of(id) ?: throw AssertionError("sherpa: $operation of lend.clock does not raise $id")
}
