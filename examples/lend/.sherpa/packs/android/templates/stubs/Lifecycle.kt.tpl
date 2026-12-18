{% import "templates/macros.tpl" as m %}
{% set l = element.data %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import app.runtime.*

{{ m.doc(l) }}public object {{ l.id | pascal }} {
    /** The events of {{ l.id }}. [id] is the event's ID in the IR. */
    public enum class Event(public val id: String) {
{% for e in l.events %}
{{ m.doc(e, "        ") }}        {{ e.id | pascal | escape }}({{ e.id | literal }}),
{% endfor %}
    }

    /**
     * [subject] after [event], with its `{{ l.subject.field }}` moved as the transitions say; null
     * when the event is ignored in the subject's state.
{% for t in l.transitions %}
     * - {{ t.id }}: {{ t.event }} from {{ t.from | join(", ") }} to {{ t.to }}
{% endfor %}
     */
    public fun apply(event: Event, subject: {{ l.subject.type | native }}): {{ l.subject.type | native }}? = TODO("not implemented: generated stub")
}
