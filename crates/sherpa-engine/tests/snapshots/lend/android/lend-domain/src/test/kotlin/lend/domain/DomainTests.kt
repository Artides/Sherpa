// sherpa: generated lend.domain/domainTests from lend.domain@0.1.0 key 947a160aeb79 by android@1.0.0. Do not edit.
package lend.domain

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test
import sherpa.runtime.*
import sherpa.runtime.testing.resourceText

/**
 * The vectors of lend.domain: each pair of state and event of each lifecycle, and values on both
 * sides of each invariant.
 */
class DomainTests {
    private val vectors = Wire.parse(resourceText("vectors.json"))

    /** The transitions of LoanLifecycle. */
    @Test
    fun test_lifecycle_LoanLifecycle() {
        val sample = vectors.at("samples").items.first { it.at("type").text == "Loan" }.at("value")
        for (pair in vectors.at("machines").items) {
            if (pair.at("machine").text != "LoanLifecycle") continue
            val outcomes = pair.at("outcomes").items
            val state = pair.at("state").text
            val name = pair.at("event").text
            if (outcomes.size > 1 || state == null || name == null) continue
            val value = JsonObject((sample as JsonObject) + ("status" to JsonPrimitive(state)))
            val subject = Wire.decode<Loan>(value)
            val event = LoanLifecycle.Event.entries.first { it.id == name }
            val after = LoanLifecycle.apply(event, subject)
            val to = outcomes.firstOrNull()?.at("to")?.text
            assertEquals("LoanLifecycle: $name in $state", to, after?.let { Wire.json(it).at("status").text })
        }
    }

    /** The invariants of Loan. */
    @Test
    fun test_invariants_Loan() {
        for (item in vectors.at("invariants").items) {
            if (item.at("type").text != "Loan") continue
            val subject = Wire.decode<Loan>(item.at("value"))
            assertEquals("Loan ${Wire.line(item.at("value"))}", item.at("breaks").text, subject.brokenInvariant())
        }
    }

    /** The invariants of Friend. */
    @Test
    fun test_invariants_Friend() {
        for (item in vectors.at("invariants").items) {
            if (item.at("type").text != "Friend") continue
            val subject = Wire.decode<Friend>(item.at("value"))
            assertEquals("Friend ${Wire.line(item.at("value"))}", item.at("breaks").text, subject.brokenInvariant())
        }
    }
}
