{% import "templates/macros.tpl" as m %}
{% set t = element.data %}
package {{ file.id | segments(".") }}

{% if element.variant == "enum" %}
import kotlinx.serialization.SerialName
{% endif %}
import kotlinx.serialization.Serializable
{{ m.imports(file) }}import sherpa.runtime.*

{% if element.variant == "enum" %}
{{ m.doc(t) }}@Serializable
public enum class {{ t.id | pascal }}(public val id: String) {
{% for v in t["values"] %}
{{ m.doc(v, "    ") }}    @SerialName({{ v.id | literal }})
    {{ v.id | pascal | escape }}({{ v.id | literal }}),
{% endfor %}
}
{% else %}
{{ m.doc(t) }}@Serializable
public data class {{ t.id | pascal }}(
{% for f in t.fields %}
{{ m.doc(f, "    ") }}    public val {{ f.id | escape }}: {{ f.type | native }}{% if f.type is startingwith("optional<") %} = null{% endif %},
{% endfor %}
){% if element.variant == "entity" %} {
    /** The value that identifies it. */
    public val identity: {% for f in t.fields if f.id == t.identity %}{{ f.type | native }}{% endfor %}

        get() = {{ t.identity | escape }}
}{% endif %}

{% endif %}
