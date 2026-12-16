{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import sherpa.runtime.*

/**
 * {{ file.id }} when the app has no implementation of it on this platform. The port is
 * optional, so each call gives the default the IR names, or else the first error it may raise,
 * and the features carry on without it.
 */
public class Default{{ name }}Port : {{ name }}Port {
{% for o in file.data.operations %}
{% if not loop.first %}

{% endif %}
{% if o.output == "unit" and (o.default is defined or not o.raises | default([])) %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): Unit = Unit
{% elif o.default is defined %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }} =
        Wire.decode<{{ o.output | native }}>(Wire.parse({{ o.default.returnsJson | literal }}))
{% elif o.raises | default([]) %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }} =
        throw {{ name }}Exception({{ name }}Error.{{ (o.raises | first).error | pascal | escape }})
{% else %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }} =
        error("sherpa: {{ o.id }} of the optional port {{ file.id }} has no default and raises nothing")
{% endif %}
{% endfor %}
}
