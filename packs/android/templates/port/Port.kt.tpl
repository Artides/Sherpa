{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set errors = file.data.errors | default([]) %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import sherpa.runtime.*

{% if errors %}
/** The errors of {{ file.id }}. [id] is the error's ID in the IR. */
public enum class {{ name }}Error(public val id: String) {
{% for e in errors %}
{{ m.doc(e, "    ") }}    {{ e.id | pascal | escape }}({{ e.id | literal }}),
{% endfor %}
    ;

    public companion object {
        /** The error whose ID is [id]; null when {{ file.id }} has none. */
        public fun of(id: String): {{ name }}Error? = entries.firstOrNull { it.id == id }
    }
}

/** An error of [{{ name }}Port], raised by one of its calls. */
public class {{ name }}Exception(public val error: {{ name }}Error) : Exception(error.id)

{% endif %}
/**
 * {{ file.data.description | default(file.data.title) }}
 *
{% if errors %}
 * A call raises an error of the IR as a [{{ name }}Exception] holding it.
{% else %}
 * {{ file.id }} raises no error.
{% endif %}
 */
public interface {{ name }}Port {
{% for o in file.data.operations %}
{% if not loop.first %}

{% endif %}
    /**
     * {{ o.description | default(o.title) }}
{% if o.raises | default([]) %}
     *
{% for r in o.raises %}
     * Raises [{{ name }}Error.{{ r.error | pascal | escape }}]{% if r.effect is defined %}, with effect {{ r.effect }}{% endif %}.
{% endfor %}
{% endif %}
     */
    public suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }}
{% endfor %}
}
