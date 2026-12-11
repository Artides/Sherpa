{{header}}
{{#if viaRoot}}
package generated.{{root.package}}

import generated.{{ir.package}}.*
{{else}}
package generated.{{ir.package}}

{{/if}}
{{#each requires}}
import generated.{{package}}.*
{{/each}}
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.fail
import org.junit.Test

/**
 * One test per scenario of the IR. Each replays the steps the reference interpreter recorded
 * and compares screen, state, view-state, visible nodes and port calls after every step.
{{#if viaRoot}}
 * End to end: the feature is reached through the composition root of the app, as a host reaches it.
 */
class EndToEnd{{Alias}}Tests {
{{else}}
 */
class ScenarioTests {
{{/if}}
{{#each scenarios}}
    /** {{title}} */
    @Test
    fun test_{{id}}() = replay("{{id}}")

{{/each}}
    private fun replay(scenario: String) = runTest {
        val resource = checkNotNull(javaClass.classLoader?.getResource("{{#if viaRoot}}vectors-{{alias}}{{else}}vectors{{/if}}.json")) { "the vectors are missing" }
        val all = Json.parseToJsonElement(resource.readText()).jsonObject["scenarios"]?.jsonArray.orEmpty()
        val found = all.firstOrNull { it.jsonObject["id"]?.jsonPrimitive?.content == scenario }
        val records = checkNotNull(found) { "the vectors have no scenario $scenario" }.jsonObject["records"]?.jsonArray.orEmpty()
{{#each ports}}
        val {{as}} = Fake{{Port}}()
{{/each}}
{{#if viaRoot}}
        val flow = {{root.Module}}Root({{#each rootArgs sep=", "}}{{as}} = {{value}}{{/each}}).make{{Alias}}Flow()
{{else}}
        val flow = {{ir.Module}}Flow({{#each ports sep=", "}}{{as}} = {{as}}{{/each}})
{{/if}}

        for (element in records) {
            val record = element.jsonObject
            val step = record["step"]
            val calls = record["calls"]?.jsonArray.orEmpty().map { it.jsonObject }
            for (call in calls) {
                val parts = call["operation"]?.jsonPrimitive?.content.orEmpty().split(".")
                val fails = call["fails"]?.takeUnless { it is JsonNull }?.jsonPrimitive?.content
                when (parts.first()) {
{{#each ports}}
                    "{{as}}" -> {{as}}.script(Fake{{Port}}.Answer(parts.last(), call["returns"], fails))
{{/each}}
                    else -> fail("$scenario, step $step: the vectors script a call to an unknown port: $parts")
                }
            }

            val action = record["action"]?.jsonObject ?: JsonObject(emptyMap())
            val where = "$scenario, step $step ($action)"
            when (action["kind"]?.jsonPrimitive?.content) {
                "start" -> {
                    val params = action["params"]?.jsonObject ?: JsonObject(emptyMap())
                    when (action["screen"]?.jsonPrimitive?.content) {
{{#each screens}}
                        "{{id}}" -> flow.open{{Id}}({{#each params sep=", "}}{{name}} = Json.decodeFromJsonElement(params.getValue("{{id}}")){{/each}})
{{/each}}
                        else -> fail("$where: unknown screen with ${params.size} parameter(s)")
                    }
                }
                "send" -> {
                    val name = action["event"]?.jsonPrimitive?.content.orEmpty()
                    val args = action["args"]?.jsonObject ?: JsonObject(emptyMap())
                    when (val top = flow.stack.value.lastOrNull()) {
{{#each screens}}
                        is {{ir.Module}}Flow.Screen.{{Id}} -> when (name) {
{{#each events}}
{{#if params}}
                            "{{id}}" -> top.model.send({{Owner}}Event.{{Id}}({{#each params sep=", "}}{{name}} = Json.decodeFromJsonElement(args.getValue("{{id}}")){{/each}}))
{{else}}
                            "{{id}}" -> top.model.send({{Owner}}Event.{{Id}})
{{/if}}
{{/each}}
                            else -> fail("$where: the screen {{id}} has no event $name with ${args.size} argument(s)")
                        }
{{/each}}
                        null -> fail("$where: no screen is open")
                    }
                }
                else -> Unit
            }

            val actual = mutableMapOf<String, JsonElement>("stack" to JsonArray(flow.stack.value.map { JsonPrimitive(it.id) }))
            when (val top = flow.stack.value.lastOrNull()) {
{{#each screens}}
                is {{ir.Module}}Flow.Screen.{{Id}} -> {
                    val state = top.model.state.value
                    actual["screen"] = JsonPrimitive("{{id}}")
                    actual["state"] = JsonPrimitive(state.phase.id)
                    actual["viewState"] = JsonObject(mapOf<String, JsonElement>({{#each fields sep=", "}}"{{id}}" to Json.encodeToJsonElement(state.{{name}}){{/each}}))
                    actual["derived"] = JsonObject(mapOf<String, JsonElement>({{#each derived sep=", "}}"{{id}}" to Json.encodeToJsonElement(state.{{name}}){{/each}}))
                    actual["visible"] = JsonArray({{Id}}Node.entries.filter { it in state.visible }.map { JsonPrimitive(it.id) })
                }
{{/each}}
                null -> Unit
            }
            val made = mutableListOf<JsonElement>()
{{#each ports}}
            for (call in {{as}}.takeCalls()) {
                made.add(JsonObject(mapOf("operation" to JsonPrimitive("{{as}}.${call.operation}"), "args" to call.args)))
            }
            assertEquals("$where: {{as}} was used in a way the scenario does not script", emptyList<String>(), {{as}}.misuse)
            assertEquals("$where: scripted answers of {{as}} were never asked for", 0, {{as}}.unanswered)
{{/each}}
            actual["calls"] = JsonArray(made)

            // What was observed, for the engine: it compares the targets with each other on these lines.
            val observed = mapOf(
                "suite" to JsonPrimitive("{{#if viaRoot}}e2e:{{alias}}{{else}}{{ir.id}}{{/if}}"),
                "scenario" to JsonPrimitive(scenario),
                "step" to (step ?: JsonNull),
                "observed" to (plain(JsonObject(actual)) ?: JsonNull)
            )
            println("SHERPA-OBSERVED " + JsonObject(observed))

            val expected = mutableMapOf<String, JsonElement?>()
            for (key in listOf("stack", "screen", "state", "viewState", "derived", "visible")) expected[key] = record[key]
            expected["calls"] = JsonArray(
                calls.map { JsonObject(mapOf("operation" to (it["operation"] ?: JsonNull), "args" to (it["args"] ?: JsonObject(emptyMap())))) }
            )
            for (key in expected.keys.sorted()) {
                if (plain(actual[key]) != plain(expected[key])) fail("$where: $key is ${actual[key]} and the IR says ${expected[key]}")
            }
        }
    }

    /** JSON without what two spellings of the same value differ in: 1 and 1.0, a null and nothing. */
    private fun plain(value: JsonElement?): JsonElement? = when (value) {
        null, is JsonNull -> null
        is JsonArray -> JsonArray(value.map { plain(it) ?: JsonNull })
        is JsonObject -> JsonObject(value.mapNotNull { (key, item) -> plain(item)?.let { key to it } }.toMap())
        is JsonPrimitive -> if (value.isString) value else value.doubleOrNull?.let { JsonPrimitive(it) } ?: value
    }
}
