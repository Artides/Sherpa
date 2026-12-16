{% import "templates/macros.tpl" as m %}
{% set s = element.data %}
{% set sn = s.id | pascal %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import sherpa.runtime.*

/** The state holder of {{ s.id }}. {{ s.description | default("") }} */
public class {{ sn }}Model(
{% for p in s.params | default([]) %}
    {{ p.id | escape }}: {{ p.type | native }},
{% endfor %}
{{ m.port_params(file, "    ") }}    navigate: suspend ({{ file.id | pascal }}Route) -> Unit,
) : {{ sn }}Modeling {
    override val phase: {{ sn }}Phase get() = TODO("sherpa: not generated")
{% for f in s.fields | default([]) %}

    override val {{ f.id | escape }}: {{ f.type | native }} get() = TODO("sherpa: not generated")
{% endfor %}
{% for d in s.derived | default([]) %}

    override val {{ d.id | escape }}: {{ d.type | native }} get() = TODO("sherpa: not generated")
{% endfor %}

    override fun isVisible(node: {{ sn }}Node): Boolean = TODO("sherpa: not generated")

    override fun isEnabled(node: {{ sn }}Node): Boolean = TODO("sherpa: not generated")

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: {{ sn }}Event): Unit = TODO("sherpa: not generated")
}
