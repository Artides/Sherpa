{{header}}
package generated.{{ir.package}}.main

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import generated.{{ir.package}}.{{app.Module}}Root
import generated.{{ir.package}}.{{app.Module}}RootView
{{#each app.ports}}
import generated.{{package}}.{{Port}}Environment
{{#unless module}}
import generated.{{package}}.Default{{Port}}
{{/unless}}
{{/each}}
{{#each app.owned}}
import {{moduleName}}.{{factory}}
{{/each}}
import java.io.File
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine

/** What the app gives the modules people own: where they keep files, how they ask for a capability, the context. */
public class SherpaEnvironment(
    public val files: File,
    public val request: suspend (String) -> Boolean,
    public val platform: Any?,
)

/** The app: every module people own, made by its factory, handed to the composition root. */
public fun make{{app.Module}}(environment: SherpaEnvironment): {{app.Module}}Root = {{app.Module}}Root(
{{#each app.ports}}
{{#if module}}
    {{as}} = {{factory}}({{Port}}Environment(environment.files, environment.request, environment.platform)),
{{else}}
    {{as}} = Default{{Port}}(),
{{/if}}
{{/each}}
)

/** The Android permissions of each capability the app declares, by its neutral name. */
private fun permissionsOf(capability: String): Array<String>? = when (capability) {
{{#each app.capabilities}}
    "{{capability}}" -> arrayOf({{#each declares.permission sep=", "}}"{{this}}"{{/each}})
{{/each}}
    else -> null
}

public class MainActivity : ComponentActivity() {
    private var pending: ((Boolean) -> Unit)? = null
    private val asker = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
        pending?.invoke(granted.values.all { it })
        pending = null
    }

    private suspend fun request(capability: String): Boolean {
        val wanted = permissionsOf(capability) ?: return false
        if (wanted.isEmpty()) return true
        return suspendCancellableCoroutine { done ->
            runOnUiThread {
                pending = { done.resume(it) }
                asker.launch(wanted)
            }
        }
    }

    private val root by lazy { make{{app.Module}}(SherpaEnvironment(filesDir, ::request, applicationContext)) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme {
                Surface(modifier = Modifier.fillMaxSize()) {
                    {{app.Module}}RootView(root = root, modifier = Modifier.safeDrawingPadding())
                }
            }
        }
    }
}
