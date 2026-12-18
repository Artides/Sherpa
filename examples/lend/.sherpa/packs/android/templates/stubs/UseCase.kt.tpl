{% import "templates/macros.tpl" as m %}
{% set u = element.data %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import app.runtime.*

{{ m.doc(u) }}public class {{ u.id | pascal }}(
{{ m.port_params(file, "    ", "private val ") }}) {
    /**
     * Runs the steps of {{ u.id }}.
{% if u.errors | default([]) %}
     * Raises {{ u.errors | join(", ") }} as a [{{ file.id | pascal }}Exception].
{% endif %}
{% for st in u.steps | default([]) %}
{% for kind, body in st | items %}
     * - {{ body.id }} ({{ kind }}){% if body.description is defined %}: {{ body.description }}{% endif %}

{% endfor %}
{% endfor %}
     */
    public suspend operator fun invoke({{ m.params(u.input) }}): {{ u.output | native }} =
        TODO("not implemented: generated stub")
}
