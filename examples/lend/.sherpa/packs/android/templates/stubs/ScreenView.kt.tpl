{% set s = element.data %}
{% set sn = s.id | pascal %}
package {{ file.id | segments(".") }}

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/**
 * The view of {{ s.id }}, with {{ s.view.nodes | length }} top-level nodes. Each node carries
 * its ID as its test tag: [{{ sn }}Node.id].
 */
@Composable
public fun {{ sn }}View(
    model: {{ sn }}Model,
    modifier: Modifier = Modifier,
): Unit = TODO("not implemented: generated stub")
