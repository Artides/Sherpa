{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set prefix = file.id | segments("_") %}
package {{ file.id | segments(".") }}
{% if file.data.strings is defined %}

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
{% endif %}

/** The texts of {{ file.id }}, by key. The words are in the string resources of each language. */
public object {{ name }}Strings {
{% if file.data.strings is defined %}
{% for k in file.data.strings.keys %}
{% if not loop.first %}

{% endif %}
{{ m.doc(k, "    ") }}{% if k.args | default([]) %}
    @Composable
    public fun {{ k.id | escape }}({% for a in k.args %}{{ a | escape }}: String{% if not loop.last %}, {% endif %}{% endfor %}): String =
        stringResource(R.string.{{ prefix }}_{{ k.id }}, {% for a in k.args %}{{ a | escape }}{% if not loop.last %}, {% endif %}{% endfor %})
{% else %}
    public val {{ k.id | escape }}: String
        @Composable get() = stringResource(R.string.{{ prefix }}_{{ k.id }})
{% endif %}
{% endfor %}
{% endif %}
}
