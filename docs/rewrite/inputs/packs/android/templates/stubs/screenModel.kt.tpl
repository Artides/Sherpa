{{header}}
package generated.{{ir.package}}

import androidx.lifecycle.ViewModel
{{#each requires}}
import generated.{{package}}.*
{{/each}}
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** The state holder of the screen {{id}}. {{description}} */
public class {{Id}}ViewModel(
{{#each params}}
    {{name}}: {{typeNative}},
{{/each}}
{{#each ports}}
    private val {{as}}: {{Port}},
{{/each}}
    private val navigate: suspend ({{ir.Module}}Route) -> Unit,
) : ViewModel(),
    {{Id}}Modeling {
    private val mutableState: MutableStateFlow<{{Id}}State> = MutableStateFlow(TODO("sherpa: not generated"))

    override val state: StateFlow<{{Id}}State> = mutableState.asStateFlow()

    override suspend fun start(): Unit = TODO("sherpa: not generated")

    override suspend fun send(event: {{Id}}Event): Unit = TODO("sherpa: not generated")
}
