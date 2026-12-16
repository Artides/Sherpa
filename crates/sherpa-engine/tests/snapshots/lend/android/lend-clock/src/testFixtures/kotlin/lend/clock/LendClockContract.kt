// sherpa: generated lend.clock/contract from lend.clock@0.1.0 key c87c8ad681b7 by android@1.0.0. Do not edit.
package lend.clock

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import sherpa.runtime.*
import sherpa.runtime.testing.Observe
import sherpa.runtime.testing.resourceText

/**
 * The contract kit of lend.clock: runs each case of the IR's contract against an
 * implementation and prints one `SHERPA-CONTRACT` line per call, for the engine to compare.
 */
public object LendClockContract {
    /** Runs every case on the port [make] gives, a new one per case. */
    public suspend fun run(make: () -> LendClockPort) {
        val all = Wire.parse(resourceText("lend/clock/cases.json"))
        for (case in all.at("cases").items) {
            val port = make()
            val id = case.at("id").text.orEmpty()
            for ((index, call) in case.at("calls").items.withIndex()) {
                val operation = call.at("operation").text.orEmpty()
                val args = call.at("with")
                val outcome = perform(port, operation, args)
                val line =
                    mapOf(
                        "case" to JsonPrimitive(id),
                        "call" to JsonPrimitive(index),
                        "operation" to JsonPrimitive(operation),
                        "args" to args,
                        outcome,
                    )
                Observe.print("SHERPA-CONTRACT", JsonObject(line))
            }
        }
    }

    private suspend fun perform(port: LendClockPort, operation: String, args: JsonElement): Pair<String, JsonElement> =
        try {
            when (operation) {
                "now" -> "result" to Wire.json(port.now())
                else -> "error" to JsonPrimitive("unknown operation")
            }
        } catch (e: LendClockException) {
            "error" to JsonPrimitive(e.error.id)
        }
}
