{% import "templates/macros.tpl" as m %}
package {{ file.id | segments(".") }}

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
{{ m.imports(file) }}import org.junit.Assert.assertEquals
import org.junit.Test
import sherpa.runtime.*
import sherpa.runtime.testing.resourceText

/**
 * The vectors of {{ file.id }}: each pair of state and event of each lifecycle, and values on both
 * sides of each invariant.
 */
class DomainTests {
    private val vectors = Wire.parse(resourceText("vectors.json"))
{% set ns = namespace(tests=file.data.lifecycles | default([]) | length) %}
{% for l in file.data.lifecycles | default([]) %}

    /** The transitions of {{ l.id }}. */
    @Test
    fun test_lifecycle_{{ l.id }}() {
        val sample = vectors.at("samples").items.first { it.at("type").text == {{ l.subject.type | literal }} }.at("value")
        for (pair in vectors.at("machines").items) {
            if (pair.at("machine").text != {{ l.id | literal }}) continue
            val outcomes = pair.at("outcomes").items
            val state = pair.at("state").text
            val name = pair.at("event").text
            if (outcomes.size > 1 || state == null || name == null) continue
            val value = JsonObject((sample as JsonObject) + ({{ l.subject.field | literal }} to JsonPrimitive(state)))
            val subject = Wire.decode<{{ l.subject.type | native }}>(value)
            val event = {{ l.id | pascal }}.Event.entries.first { it.id == name }
            val after = {{ l.id | pascal }}.apply(event, subject)
            val to = outcomes.firstOrNull()?.at("to")?.text
            assertEquals("{{ l.id }}: $name in $state", to, after?.let { Wire.json(it).at({{ l.subject.field | literal }}).text })
        }
    }
{% endfor %}
{% for t in file.data.types if t.entity is defined or t.value is defined %}
{% set d = t.entity if t.entity is defined else t.value %}
{% if d.invariants | default([]) %}
{% set ns.tests = ns.tests + 1 %}

    /** The invariants of {{ d.id }}. */
    @Test
    fun test_invariants_{{ d.id }}() {
        for (item in vectors.at("invariants").items) {
            if (item.at("type").text != {{ d.id | literal }}) continue
            val subject = Wire.decode<{{ d.id | pascal }}>(item.at("value"))
            assertEquals("{{ d.id }} ${Wire.line(item.at("value"))}", item.at("breaks").text, subject.brokenInvariant())
        }
    }
{% endif %}
{% endfor %}
{% if ns.tests == 0 %}

    /** The vectors read: {{ file.id }} declares no lifecycle and no invariant. */
    @Test
    fun test_vectors() {
        check(vectors is JsonObject)
    }
{% endif %}
}
