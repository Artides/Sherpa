{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set errors = file.data.errors | default([]) %}
package {{ file.id | segments(".") }}

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
{{ m.imports(file) }}import sherpa.runtime.*
import sherpa.runtime.testing.Observe
import sherpa.runtime.testing.resourceText

/**
 * The contract kit of {{ file.id }}: runs each case of the IR's contract against an
 * implementation and prints one `SHERPA-CONTRACT` line per call, for the engine to compare.
 */
public object {{ name }}Contract {
    /** Runs every case on the port [make] gives, a new one per case. */
    public suspend fun run(make: () -> {{ name }}Port) {
        val all = Wire.parse(resourceText("{{ file.id | segments('/') }}/cases.json"))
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

    private suspend fun perform(port: {{ name }}Port, operation: String, args: JsonElement): Pair<String, JsonElement> =
        try {
            when (operation) {
{% for o in file.data.operations %}
{% set call %}port.{{ o.id | escape }}({% for p in o.input %}Wire.decode<{{ p.type | native }}>(args.at({{ p.id | literal }})){% if not loop.last %}, {% endif %}{% endfor %}){% endset %}
{% if o.output == "unit" %}
                {{ o.id | literal }} -> {
                    {{ call }}
                    "result" to JsonNull
                }
{% else %}
                {{ o.id | literal }} -> "result" to Wire.json({{ call }})
{% endif %}
{% endfor %}
                else -> "error" to JsonPrimitive("unknown operation")
            }
{% if errors %}
        } catch (e: {{ name }}Exception) {
            "error" to JsonPrimitive(e.error.id)
{% else %}
        } catch (e: Exception) {
            "error" to JsonPrimitive(e.toString())
{% endif %}
        }
}
