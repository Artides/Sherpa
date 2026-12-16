{{header}}
package generated.{{ir.package}}

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test

/** The vectors of the domain IR: every pair of state and event of each machine, and values on both sides of each invariant. */
class DomainTests {
    private fun vectors(): JsonObject {
        val resource = checkNotNull(javaClass.classLoader?.getResource("vectors.json")) { "vectors.json is missing" }
        return Json.parseToJsonElement(resource.readText()).jsonObject
    }

    @Test
    fun test_vectors() {
        assertNotNull(vectors())
    }
{{#each machines}}

    /** {{title}} */
    @Test
    fun test_machine_{{id}}() {
        val all = vectors()
        val sample = all.getValue("samples").jsonObject.getValue("{{subject.type}}").jsonObject
        for (item in all["machines"]?.jsonArray.orEmpty()) {
            val pair = item.jsonObject
            if (pair["machine"]?.jsonPrimitive?.content != "{{id}}") continue
            val outcomes = pair["outcomes"]?.jsonArray.orEmpty()
            if (outcomes.size > 1) continue
            val state = pair.getValue("state").jsonPrimitive.content
            val name = pair.getValue("event").jsonPrimitive.content
            val subject: {{subject.type}} = Json.decodeFromJsonElement(JsonObject(sample + ("{{subject.field}}" to JsonPrimitive(state))))
            val event = {{Id}}.Event.entries.first { it.id == name }
            val after = {{Id}}.apply(event, subject)
            val to = outcomes.firstOrNull()?.jsonObject?.get("to")?.jsonPrimitive?.content
            assertEquals("{{id}}: $name in $state must ${to?.let { "lead to $it" } ?: "be ignored"}", to, after?.{{subject.field}}?.id)
        }
    }
{{/each}}
{{#each checked}}

    /** The invariants of {{id}}. */
    @Test
    fun test_invariants_{{id}}() {
        for (item in vectors()["invariants"]?.jsonArray.orEmpty()) {
            val case = item.jsonObject
            if (case["type"]?.jsonPrimitive?.content != "{{id}}") continue
            val subject: {{Id}} = Json.decodeFromJsonElement(case.getValue("value"))
            val broken = case["broken"]?.takeUnless { it is JsonNull }?.jsonPrimitive?.content
            assertEquals("{{id}} ${case["value"]}", broken, subject.brokenInvariant())
        }
    }
{{/each}}
}
