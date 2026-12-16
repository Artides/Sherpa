{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import sherpa.runtime.*

/**
 * {{ file.id }} with the time limits of the IR: a call that takes longer than its limit
 * raises the error the IR names for it.
 */
public class Timed{{ name }}Port(private val wrapped: {{ name }}Port) : {{ name }}Port {
{% for o in file.data.operations %}
{% if not loop.first %}

{% endif %}
{% if o.timing is defined and o.timing.timeoutMs is defined and o.timing.onTimeout is defined %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }} =
        withTimeLimit({{ o.timing.timeoutMs }}L, { {{ name }}Exception({{ name }}Error.{{ o.timing.onTimeout | pascal | escape }}) }) {
            wrapped.{{ o.id | escape }}({{ m.args(o.input) }})
        }
{% else %}
    override suspend fun {{ o.id | escape }}({{ m.params(o.input) }}): {{ o.output | native }} =
        wrapped.{{ o.id | escape }}({{ m.args(o.input) }})
{% endif %}
{% endfor %}
}
