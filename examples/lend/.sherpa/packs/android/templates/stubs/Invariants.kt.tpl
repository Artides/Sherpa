{% import "templates/macros.tpl" as m %}
{% set t = element.data %}
package {{ file.id | segments(".") }}

{{ m.imports(file) }}import app.runtime.*

/**
 * The ID of the first invariant of {{ t.id }} that does not hold, in the order the IR declares
 * them; null when every one holds.
{% for i in t.invariants %}
 * - {{ i.id }}: {{ i.description | default(i.id) }}
{% endfor %}
 */
public fun {{ t.id | pascal }}.brokenInvariant(): String? = TODO("not implemented: generated stub")
