{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set nav = file.data.navigation %}
{# A type of a case's parameter. A named type of a required file is written with its package: a
   case of the same name would hide it inside the sealed interface. #}
{% macro kt(t) %}{% set ns = namespace(out=t | native) %}{% set inner = t[5:-1] if t[:5] == "list<" else t %}{% if "<" not in inner and "." in inner %}{% set parts = inner | split(".") | list %}{% for r in file.requires | default([]) if r.alias == parts[0] %}{% set q = (r.ir | segments(".")) ~ "." ~ (parts[1] | pascal) %}{% set ns.out = ("List<" ~ q ~ ">") if t[:5] == "list<" else q %}{% endfor %}{% endif %}{{ ns.out }}{% endmacro %}
{% macro props(list) %}{% for p in list %}public val {{ p.id | escape }}: {{ kt(p.type) }}{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
{# A case of a sealed interface: a data class with the parameters, or a data object. #}
{% macro case(id, params, parent) %}
{% if params %}
    public data class {{ id | pascal | escape }}({{ props(params) }}) : {{ parent }}
{% else %}
    public data object {{ id | pascal | escape }} : {{ parent }}
{% endif %}
{% endmacro %}
package {{ file.id | segments(".") }}

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
{{ m.imports(file) }}import app.runtime.*

/** Where {{ file.id }} can go. A screen asks for a route; the flow makes the move. */
public sealed interface {{ name }}Route {
{% for r in nav.routes %}
{% if not loop.first %}

{% endif %}
{{ m.doc(r, "    ") }}{% if r.kind == "back" %}
{{ case(r.id, [], name ~ "Route") }}{% else %}
{% for s in file.data.screens if s.id == r.to %}
{{ case(r.id, s.params | default([]), name ~ "Route") }}{% endfor %}
{% endif %}
{% endfor %}
{% for x in nav.exits | default([]) %}

    /** Leaves the feature through its exit {{ x.id }}. */
{{ case(x.id, x.params | default([]), name ~ "Route") }}{% endfor %}
}

{% if nav.exits | default([]) %}
/** How {{ file.id }} can be left, for the app to wire. */
public sealed interface {{ name }}Exit {
{% for x in nav.exits %}
{% if not loop.first %}

{% endif %}
{{ m.doc(x, "    ") }}{{ case(x.id, x.params | default([]), name ~ "Exit") }}{% endfor %}
}
{% else %}
/** How {{ file.id }} can be left, for the app to wire: it has no exit. */
public sealed interface {{ name }}Exit
{% endif %}
{% for s in file.data.screens %}
{% set sn = s.id | pascal %}

// {{ s.id }}

/** The states of the screen {{ s.id }}. [id] is the state's ID in the IR. */
public enum class {{ sn }}Phase(public val id: String) {
{% for st in s.machine.states %}
{{ m.doc(st, "    ") }}    {{ st.id | pascal | escape }}({{ st.id | literal }}),
{% endfor %}
}

/** The events of the screen {{ s.id }}. */
public sealed interface {{ sn }}Event {
{% for e in s.machine.events %}
{{ m.doc(e, "    ") }}{{ case(e.id, e.params | default([]), sn ~ "Event") }}
{% endfor %}
    public companion object {
        /**
         * The event a scenario names, with its arguments decoded; null for a name the screen
         * does not have or arguments that are not of its types.
         */
        public fun decoded(name: String, with: JsonElement): {{ sn }}Event? {
            return when (name) {
{% for e in s.machine.events %}
{% if e.params | default([]) %}
                {{ e.id | literal }} ->
                    {{ e.id | pascal | escape }}(
{% for p in e.params %}
                        {{ p.id | escape }} = Wire.decode<{{ kt(p.type) }}>(with.at({{ p.id | literal }})) { return null },
{% endfor %}
                    )
{% else %}
                {{ e.id | literal }} -> {{ e.id | pascal | escape }}
{% endif %}
{% endfor %}
                else -> null
            }
        }
    }
}

/** The nodes of the view of {{ s.id }}, in document order. [id] is the node's test tag. */
public enum class {{ sn }}Node(public val id: String) {
{{ m.node_entries(s.view.nodes, "    ") }}}

/** What the state holder of {{ s.id }} gives its view and its tests. */
public interface {{ sn }}Modeling {
    /** The state the screen is in. */
    public val phase: {{ sn }}Phase
{% for f in s.fields | default([]) %}

{{ m.doc(f, "    ") }}    public val {{ f.id | escape }}: {{ f.type | native }}
{% endfor %}
{% for d in s.derived | default([]) %}

{{ m.doc(d, "    ") }}    public val {{ d.id | escape }}: {{ d.type | native }}
{% endfor %}

    /** Whether [node] is shown. */
    public fun isVisible(node: {{ sn }}Node): Boolean

    /** Whether [node] can be used. */
    public fun isEnabled(node: {{ sn }}Node): Boolean

    /** Enters the initial state and runs what it runs on entry, to the end. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: {{ sn }}Event)

    /** What a test observes of the screen, in the vectors' terms. */
    public fun testObserved(): Map<String, JsonElement> =
        mapOf(
            "state" to JsonPrimitive(phase.id),
{% if s.fields | default([]) %}
            "fields" to
                JsonObject(
                    mapOf(
{% for f in s.fields %}
                        {{ f.id | literal }} to Wire.json({{ f.id | escape }}),
{% endfor %}
                    ),
                ),
{% else %}
            "fields" to JsonObject(emptyMap()),
{% endif %}
{% if s.derived | default([]) %}
            "derived" to
                JsonObject(
                    mapOf(
{% for d in s.derived %}
                        {{ d.id | literal }} to Wire.json({{ d.id | escape }}),
{% endfor %}
                    ),
                ),
{% else %}
            "derived" to JsonObject(emptyMap()),
{% endif %}
            "visible" to
                JsonObject(
                    {{ sn }}Node.entries.filter(::isVisible).associate { it.id to JsonPrimitive(isEnabled(it)) },
                ),
        )
}
{% endfor %}
