{{header}}
package sherpa.consumer

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import generated.{{ir.package}}.{{app.Module}}RootView
import generated.{{ir.package}}.library.{{app.Module}}Overrides
import generated.{{ir.package}}.library.SherpaEnvironment
import generated.{{ir.package}}.library.make{{app.Module}}

/** The consuming app, wired as INTEGRATION.md says: the library's entry, with one port of its own. */
public class MainActivity : ComponentActivity() {
    private val root by lazy {
        make{{app.Module}}(
            SherpaEnvironment(filesDir, { false }, applicationContext),
            {{app.Module}}Overrides({{library.override.as}} = Consumer{{library.override.Port}}(filesDir)),
        )
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                Surface {
                    {{app.Module}}RootView(root = root)
                }
            }
        }
    }
}
