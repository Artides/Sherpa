{% import "templates/macros.tpl" as m %}
{% set e = element.data %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import sherpa.runtime.*

{% if e.fields | default([]) %}
{{ m.doc(e) }}public data class {{ e.id | pascal }}(
{% for f in e.fields %}
{{ m.doc(f, "    ") }}    public val {{ f.id | escape }}: {{ f.type | native }},
{% endfor %}
) : Exception({{ e.id | literal }})
{% else %}
{{ m.doc(e) }}public class {{ e.id | pascal }} : Exception({{ e.id | literal }})
{% endif %}
