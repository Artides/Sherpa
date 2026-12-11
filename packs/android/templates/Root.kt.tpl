{{header}}
package generated.{{ir.package}}

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
{{#each requires}}
import generated.{{package}}.*
{{/each}}

/**
 * {{description}}
 * The composition root: it hands every feature the ports the composition IR wires to it.
 * Whoever hosts the app creates the modules people own and gives them here.
 */
public class {{ir.Module}}Root({{#each wiredPorts sep=", "}}private val {{as}}: {{Port}}{{/each}}) {
{{#each features}}
    /** {{description}} */
    public fun make{{Alias}}Flow(): {{Module}}Flow = {{Module}}Flow({{#each ports sep=", "}}{{as}} = {{wired}}{{/each}})
{{/each}}
}

/** The app on screen: it starts where the composition IR says. */
@Composable
public fun {{ir.Module}}RootView(root: {{ir.Module}}Root, modifier: Modifier = Modifier) {
    val flow = remember(root) { root.make{{start.Alias}}Flow() }
    {{start.Module}}FlowView(flow = flow, modifier = modifier)
}
