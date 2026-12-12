{{header}}
package generated.{{ir.package}}

{{#each requires}}
import generated.{{package}}.*
{{/each}}
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * The view tests of {{ir.id}}. Each scenario is replayed as its scenario test replays it; after every step
 * the screen on top is composed and its semantics tree read: the nodes tagged with the ID of a node of the IR,
 * in reading order, with what assistive technology says and whether they are enabled. The tree is printed
 * for the engine, which compares it with the tree it computed from the IR (views.json).
 */
@RunWith(RobolectricTestRunner::class)
class ViewTests {
    @get:Rule
    val compose = createComposeRule()

{{#each scenarios}}
    /** {{title}} */
    @Test
    fun test_view_{{id}}() = replay("{{id}}")

{{/each}}
    private fun resource(name: String): List<JsonObject> {
        val url = checkNotNull(javaClass.classLoader?.getResource("$name.json")) { "$name.json is missing" }
        return Json.parseToJsonElement(url.readText()).jsonObject["scenarios"]?.jsonArray.orEmpty().map { it.jsonObject }
    }

    private fun replay(scenario: String) {
        val suite = "{{ir.id}}"
        val records = resource("vectors").first { it["id"]?.jsonPrimitive?.content == scenario }["records"]?.jsonArray.orEmpty()
        val expected = resource("views").first { it["id"]?.jsonPrimitive?.content == scenario }["steps"]?.jsonArray.orEmpty().map { it.jsonObject }
{{#each ports}}
        val {{as}} = Fake{{Port}}()
{{/each}}
        val flow = {{ir.Module}}Flow({{#each ports sep=", "}}{{as}} = {{as}}{{/each}})
        val shown = mutableStateOf<(@Composable () -> Unit)?>(null)
        compose.setContent { shown.value?.invoke() }

        for (element in records) {
            val record = element.jsonObject
            val step = record["step"]?.jsonPrimitive?.intOrNull ?: -1
            for (call in record["calls"]?.jsonArray.orEmpty().map { it.jsonObject }) {
                val parts = call["operation"]?.jsonPrimitive?.content.orEmpty().split(".")
                val fails = call["fails"]?.takeUnless { it is JsonNull }?.jsonPrimitive?.content
                when (parts.first()) {
{{#each ports}}
                    "{{as}}" -> runBlocking { {{as}}.script(Fake{{Port}}.Answer(parts.last(), call["returns"], fails)) }
{{/each}}
                    else -> fail("$scenario, step $step: the vectors script a call to an unknown port: $parts")
                }
            }
            val action = record["action"]?.jsonObject ?: JsonObject(emptyMap())
            runBlocking {
                when (action["kind"]?.jsonPrimitive?.content) {
                    "start" -> {
                        val params = action["params"]?.jsonObject ?: JsonObject(emptyMap())
                        when (action["screen"]?.jsonPrimitive?.content) {
{{#each screens}}
                            "{{id}}" -> flow.open{{Id}}({{#each params sep=", "}}{{name}} = Json.decodeFromJsonElement(params.getValue("{{id}}")){{/each}})
{{/each}}
                            else -> fail("$scenario, step $step: unknown screen with ${params.size} parameter(s)")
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
                                else -> fail("$scenario, step $step: the screen {{id}} has no event $name with ${args.size} argument(s)")
                            }
{{/each}}
                            null -> fail("$scenario, step $step: no screen is open")
                        }
                    }
                    else -> Unit
                }
            }
            shown.value = when (val top = flow.stack.value.lastOrNull()) {
{{#each screens}}
                is {{ir.Module}}Flow.Screen.{{Id}} -> ({ {{Id}}Screen(top.model) })
{{/each}}
                null -> null
            }
            compose.waitForIdle()
            val want = expected.firstOrNull { it["step"]?.jsonPrimitive?.intOrNull == step }?.get("tree")?.jsonArray.orEmpty().map { it.jsonObject }
            val tree = read(compose.onRoot(useUnmergedTree = true).fetchSemanticsNode(), want)
            val line = mapOf("suite" to JsonPrimitive(suite), "scenario" to JsonPrimitive(scenario), "step" to JsonPrimitive(step), "tree" to JsonArray(tree))
            println("SHERPA-VIEW " + JsonObject(line))
            // The engine compares the tree with the IR's at G3 and names the rule (0100); the test only observes.
        }
    }

    /** The nodes tagged with an ID of the IR, in reading order. The k-th node of an ID under a list gets the k-th item key the IR expects. */
    private fun read(root: SemanticsNode, want: List<JsonObject>): List<JsonElement> {
        val found = mutableListOf<JsonObject>()
        // What assistive technology reads for a node: its own text, else the texts of the children it merges, as a button
        // reads its label; a child tagged with an ID of its own is a node of its own and is not read here.
        fun textOf(node: SemanticsNode): String {
            // A text field reads its label first and then its supporting text, which is the field's error and not its label.
            if (node.config.getOrNull(SemanticsProperties.EditableText) != null) {
                return node.config.getOrNull(SemanticsProperties.Text)?.firstOrNull()?.text
                    ?: node.children.filter { it.config.getOrNull(SemanticsProperties.TestTag) == null }.map { textOf(it) }.firstOrNull { it.isNotEmpty() }
                    ?: ""
            }
            node.config.getOrNull(SemanticsProperties.Text)?.let { texts -> return texts.joinToString(" ") { it.text } }
            return node.children.filter { it.config.getOrNull(SemanticsProperties.TestTag) == null }.map { textOf(it) }.filter { it.isNotEmpty() }.joinToString(" ")
        }
        fun walk(node: SemanticsNode) {
            val tag = node.config.getOrNull(SemanticsProperties.TestTag)
            if (tag != null) {
                val label = node.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ") ?: textOf(node)
                val enabled = node.config.getOrNull(SemanticsProperties.Disabled) == null
                found.add(JsonObject(mapOf("id" to JsonPrimitive(tag), "label" to JsonPrimitive(label), "enabled" to JsonPrimitive(enabled))))
            }
            node.children.forEach { walk(it) }
        }
        walk(root)
        val seen = mutableMapOf<String, Int>()
        return found.map { entry ->
            val id = entry["id"]?.jsonPrimitive?.content.orEmpty()
            val items = want.filter { it["id"]?.jsonPrimitive?.content == id }.mapNotNull { it["item"]?.jsonPrimitive?.content }
            val k = seen.getOrDefault(id, 0)
            seen[id] = k + 1
            val fields = entry.toMutableMap()
            if (k < items.size) fields["item"] = JsonPrimitive(items[k])
            if (want.firstOrNull { it["id"]?.jsonPrimitive?.content == id }?.get("enabled")?.jsonPrimitive?.booleanOrNull == null) fields.remove("enabled")
            JsonObject(fields)
        }
    }
}
