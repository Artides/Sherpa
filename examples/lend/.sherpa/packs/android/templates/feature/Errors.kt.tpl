{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
package {{ file.id | segments(".") }}

/**
 * The errors of {{ file.id }}, as its use cases raise them. [id] is the error's ID in the IR.
 *
 * @property handling How the person deals with it: `retry`, `correct` or `acknowledge`.
 * @property surface Where it is shown: `blocking`, `notice` or `field`.
 * @property message The key of the text the person reads.
 */
public enum class {{ name }}Error(
    public val id: String,
    public val handling: String,
    public val surface: String,
    public val message: String,
) {
{% for e in file.data.errors | default([]) %}
{{ m.doc(e, "    ") }}    {{ e.id | pascal | escape }}({{ e.id | literal }}, {{ e.handling | literal }}, {{ e.outcome.surface | literal }}, {{ e.outcome.message | literal }}),
{% endfor %}
    ;

    public companion object {
        /** The error whose ID is [id]; null when {{ file.id }} has none. */
        public fun of(id: String): {{ name }}Error? = entries.firstOrNull { it.id == id }
    }
}

/** An error of {{ file.id }}, raised by one of its use cases. */
public class {{ name }}Exception(public val error: {{ name }}Error) : Exception(error.id)
