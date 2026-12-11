package notes.host

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import generated.notes.app.NotesAppRoot
import generated.notes.app.NotesAppRootView
import notestore.JsonFileNoteStore

/**
 * The host of the notes sample. It makes what people own, the store that keeps the notes in the app's files,
 * and hands it to the composition root sherpa generated. Everything on screen comes from the generated code.
 */
class MainActivity : ComponentActivity() {
    private val root by lazy { NotesAppRoot(store = JsonFileNoteStore(filesDir)) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme {
                Surface(modifier = Modifier.fillMaxSize()) {
                    NotesAppRootView(root = root, modifier = Modifier.safeDrawingPadding())
                }
            }
        }
    }
}
