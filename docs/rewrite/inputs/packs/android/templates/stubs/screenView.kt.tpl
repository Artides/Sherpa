{{header}}
package generated.{{ir.package}}

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
{{#each requires}}
import generated.{{package}}.*
{{/each}}

/** The view of the screen {{id}}. {{description}} */
@Composable
public fun {{Id}}Screen(model: {{Id}}ViewModel, modifier: Modifier = Modifier) {
    Text(text = "sherpa: not generated", modifier = modifier)
}
