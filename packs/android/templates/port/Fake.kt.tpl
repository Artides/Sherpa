{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set errors = file.data.errors | default([]) %}
package {{ file.id | segments(".") }}

import kotlinx.serialization.json.JsonElement
{{ m.imports(file) }}import sherpa.runtime.*
import sherpa.runtime.testing.Answer
import sherpa.runtime.testing.Script

/**
 * {{ file.id }} answered by a scenario's script: each call takes the answer the vectors recorded
 * for it, under the alias the feature gives the port.
 */
public class Fake{{ name }}Port(private val script: Script, private val alias: String) : {{ name }}Port {
{% for o in file.data.operations %}
{% if not loop.first %}

{% endif %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }} {
{% if o.input %}
        val arguments =
            mapOf(
{% for p in o.input %}
                {{ p.id | literal }} to Wire.json({{ p.id | escape }}),
{% endfor %}
            )
{% else %}
        val arguments = emptyMap<String, JsonElement>()
{% endif %}
        return when (val answer = script.answer(alias + {{ ("." ~ o.id) | literal }}, arguments)) {
{% if o.output == "unit" %}
            is Answer.Returns -> Unit
{% else %}
            is Answer.Returns -> Wire.decode<{{ o.output | native }}>(answer.value)
{% endif %}
{% if o.raises | default([]) %}
            is Answer.Fails -> throw {{ name }}Exception(raised({{ o.id | literal }}, answer.error))
{% else %}
            is Answer.Fails -> throw AssertionError("sherpa: {{ o.id }} raises nothing, not ${answer.error}")
{% endif %}
        }
    }
{% endfor %}
{% if errors %}

    private fun raised(operation: String, id: String): {{ name }}Error =
        {{ name }}Error.of(id) ?: throw AssertionError("sherpa: $operation of {{ file.id }} does not raise $id")
{% endif %}
}
