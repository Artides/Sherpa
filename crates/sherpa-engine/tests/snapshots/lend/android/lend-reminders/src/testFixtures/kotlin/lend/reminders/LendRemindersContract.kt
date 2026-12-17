// Generated lend.reminders/contract from lend.reminders@0.1.0 key 86840ee2ca97 by android@1.0.0. Do not edit.
package lend.reminders

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import lend.domain.*
import app.runtime.*
import app.runtime.testing.Observe
import app.runtime.testing.resourceText

/**
 * The contract kit of lend.reminders: runs each case of the IR's contract against an
 * implementation and prints one `PORT-CONTRACT` line per call, for the engine to compare.
 */
public object LendRemindersContract {
    /** Runs every case on the port [make] gives, a new one per case. */
    public suspend fun run(make: () -> LendRemindersPort) {
        val all = Wire.parse(resourceText("lend/reminders/cases.json"))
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
                Observe.print("PORT-CONTRACT", JsonObject(line))
            }
        }
    }

    private suspend fun perform(port: LendRemindersPort, operation: String, args: JsonElement): Pair<String, JsonElement> =
        try {
            when (operation) {
                "schedule" -> "result" to Wire.json(port.schedule(Wire.decode<Loan>(args.at("loan"))))
                "cancel" -> {
                    port.cancel(Wire.decode<String>(args.at("loanId")))
                    "result" to JsonNull
                }
                else -> "error" to JsonPrimitive("unknown operation")
            }
        } catch (e: LendRemindersException) {
            "error" to JsonPrimitive(e.error.id)
        }
}
