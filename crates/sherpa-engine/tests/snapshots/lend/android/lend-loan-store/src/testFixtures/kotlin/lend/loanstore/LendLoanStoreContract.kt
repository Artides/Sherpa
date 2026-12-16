// sherpa: generated lend.loan-store/contract from lend.loan-store@0.1.0 key d2fa7c82c1f3 by android@1.0.0. Do not edit.
package lend.loanstore

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import lend.domain.*
import sherpa.runtime.*
import sherpa.runtime.testing.Observe
import sherpa.runtime.testing.resourceText

/**
 * The contract kit of lend.loan-store: runs each case of the IR's contract against an
 * implementation and prints one `SHERPA-CONTRACT` line per call, for the engine to compare.
 */
public object LendLoanStoreContract {
    /** Runs every case on the port [make] gives, a new one per case. */
    public suspend fun run(make: () -> LendLoanStorePort) {
        val all = Wire.parse(resourceText("lend/loanstore/cases.json"))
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

    private suspend fun perform(port: LendLoanStorePort, operation: String, args: JsonElement): Pair<String, JsonElement> =
        try {
            when (operation) {
                "listLoans" -> "result" to Wire.json(port.listLoans())
                "saveLoan" -> "result" to Wire.json(port.saveLoan(Wire.decode<Loan>(args.at("loan"))))
                "listFriends" -> "result" to Wire.json(port.listFriends())
                "saveFriend" -> "result" to Wire.json(port.saveFriend(Wire.decode<Friend>(args.at("friend"))))
                else -> "error" to JsonPrimitive("unknown operation")
            }
        } catch (e: LendLoanStoreException) {
            "error" to JsonPrimitive(e.error.id)
        }
}
