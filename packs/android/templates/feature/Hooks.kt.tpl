{% set name = file.id | pascal %}
package {{ file.id | segments(".") }}

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect

/**
 * Where a neutral hook is called: the hook, its screen, and the node or moment it is attached to.
 * A hook gets nothing else: no state holder and no way to send an event. It may change how
 * something looks or moves, never what the IR observes.
 */
public data class {{ name }}HookContext(
    public val hook: String,
    public val screen: String,
    public val node: String?,
    public val moment: String?,
)

/** The body of a neutral hook. */
public typealias {{ name }}Hook = (context: {{ name }}HookContext) -> Unit

/**
 * The neutral hooks of {{ file.id }}. Each does nothing until the host installs a body people
 * wrote under native/{{ pack.target }}/hooks/{{ file.id | kebab }}/.
 */
public object {{ name }}Hooks {
{% for h in file.data.hooks | default([]) %}
{% if not loop.first %}

{% endif %}
    /** {{ h.description | default(h.id) }} ({{ h.purpose }}; at {% if h.at.node is defined %}node {{ h.at.node.node }} of {{ h.at.node.screen }}{% else %}{{ h.at | items | first | first }}{% endif %}) */
    public var {{ h.id | escape }}: {{ name }}Hook = {}
{% endfor %}
}

/** Calls a neutral hook of a node when the node first appears. */
@Composable
public fun {{ name }}HookEffect(hook: {{ name }}Hook, context: {{ name }}HookContext) {
    LaunchedEffect(context) { hook(context) }
}
