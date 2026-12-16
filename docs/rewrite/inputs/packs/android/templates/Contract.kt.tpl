{{header}}
package generated.{{ir.package}}

{{#each requires}}
import generated.{{package}}.*
{{/each}}
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * The contract of {{ir.Port}} as calls to make. The engine chose them from the port IR and checks
 * the postconditions on what this prints; an implementation passes when the engine says so.
 */
public object {{ir.Port}}Contract {
    /** Every line of an observation starts with this: it is what the engine looks for. */
    public const val MARKER: String = "SHERPA-CONTRACT "

    /** The cases, as JSON: each is a list of calls made on a new implementation. */
    public val cases: String
        get() = checkNotNull({{ir.Port}}Contract::class.java.getResource("contract-cases.json")) { "contract-cases.json is missing" }.readText()

    /** Runs every case and gives one line of JSON per call, each starting with the marker. */
    public suspend fun observe(make: suspend () -> {{ir.Port}}): List<String> {
        val lines = mutableListOf<String>()
        for (item in Json.parseToJsonElement(cases).jsonArray) {
            val name = item.jsonObject["id"]?.jsonPrimitive?.content.orEmpty()
            val implementation = try {
                make()
            } catch (failure: Exception) {
                lines.add(line(mapOf("case" to JsonPrimitive(name), "error" to JsonPrimitive("undeclared: the implementation could not be made: $failure"))))
                continue
            }
            item.jsonObject["calls"]?.jsonArray.orEmpty().forEachIndexed { index, call ->
                val operation = call.jsonObject["operation"]?.jsonPrimitive?.content.orEmpty()
                val args = call.jsonObject["args"]?.jsonObject ?: JsonObject(emptyMap())
                val seen = mutableMapOf<String, JsonElement>(
                    "case" to JsonPrimitive(name),
                    "call" to JsonPrimitive(index),
                    "operation" to JsonPrimitive(operation),
                    "args" to args
                )
                try {
                    when (operation) {
{{#each operations}}
                        "{{id}}" -> {
{{#each input}}
                            val {{name}}: {{typeNative}} = Json.decodeFromJsonElement(args.getValue("{{id}}"))
{{/each}}
                            when (val result = implementation.{{name}}({{#each input sep=", "}}{{name}} = {{name}}{{/each}})) {
                                is {{ir.Port}}Result.Failed -> seen["error"] = JsonPrimitive(result.error.id)
{{#if returnsValue}}
                                is {{ir.Port}}Result.Ok -> seen["result"] = Json.encodeToJsonElement<{{outputNative}}>(result.value)
{{else}}
                                is {{ir.Port}}Result.Ok -> Unit
{{/if}}
                            }
                        }
{{/each}}
                        else -> seen["error"] = JsonPrimitive("undeclared: the port has no operation $operation")
                    }
                } catch (failure: Exception) {
                    // Not an error of the port: the implementation threw, or the arguments or the result are no JSON of their type.
                    seen["error"] = JsonPrimitive("undeclared: $failure")
                }
                lines.add(line(seen))
            }
        }
        return lines
    }

    private fun line(seen: Map<String, JsonElement>): String = MARKER + JsonObject(seen.toSortedMap()).toString()
}
