package steps.host

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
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
import generated.steps.app.StepsAppRoot
import generated.steps.app.StepsAppRootView
import stepsensor.CounterStepSensor

/**
 * The host of the step-counter pilot. Written by people; sherpa never writes here.
 *
 * It asks for ACTIVITY_RECOGNITION, which the manifest declares, once, on Android 10 and later; makes what people own, the
 * step sensor on the device's step counter, which keeps its samples in the app's files; and hands it to the composition root
 * sherpa generated. The answer reaches the feature through the port (`access`), so the screen shows denied without the host
 * doing anything more.
 *
 * Written against the names that follow from the pilot's IDs (D-005 of its log: `steps.app` gives `StepsAppRoot`) and the
 * module its owner will write (`native/android/stepsensor`, `CounterStepSensor`). It cannot be built before the IR is frozen,
 * the code generated and the module written.
 */
class MainActivity : ComponentActivity() {
    private val root by lazy { StepsAppRoot(stepSensor = CounterStepSensor(applicationContext, filesDir)) }

    private val askAccess = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q &&
            checkSelfPermission(Manifest.permission.ACTIVITY_RECOGNITION) != PackageManager.PERMISSION_GRANTED &&
            savedInstanceState == null
        ) {
            askAccess.launch(Manifest.permission.ACTIVITY_RECOGNITION)
        }
        enableEdgeToEdge()
        setContent {
            MaterialTheme {
                Surface(modifier = Modifier.fillMaxSize()) {
                    StepsAppRootView(root = root, modifier = Modifier.safeDrawingPadding())
                }
            }
        }
    }
}
