{{header}}
package generated.{{ir.package}}

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
{{#each requires}}
import generated.{{package}}.*
{{/each}}
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** The screens that are open and the moves between them, as the navigation of the IR declares them. */
public class {{ir.Module}}Flow({{#each ports sep=", "}}private val {{as}}: {{Port}}{{/each}}) {
    public sealed interface Screen {
        /** The ID of the screen in the IR. */
        public val id: String
{{#each screens}}

        public data class {{Id}}(public val model: {{Id}}ViewModel) : Screen {
            override val id: String = "{{id}}"
        }
{{/each}}
    }

    private val mutableStack: MutableStateFlow<List<Screen>> = MutableStateFlow(emptyList())

    /** The open screens, the first at the bottom. */
    public val stack: StateFlow<List<Screen>> = mutableStack.asStateFlow()

    /** How the last move is animated; null when the IR names no motion for it. */
    public var motion: FiniteAnimationSpec<Float>? = null
        private set
{{#each entries}}

    /** {{description}} */
    public suspend fun start{{Id}}() {
        open{{screen}}()
    }
{{/each}}
{{#each screens}}

    /** Opens the screen {{id}} on top of the others. */
    public suspend fun open{{Id}}({{#each params}}{{name}}: {{typeNative}}, {{/each}}animation: FiniteAnimationSpec<Float>? = null) {
        val model = {{Id}}ViewModel({{#each params}}{{name}} = {{name}}, {{/each}}{{#each @root.ports}}{{as}} = {{as}}, {{/each}}navigate = { route -> go(route) })
        motion = animation
        mutableStack.value = mutableStack.value + Screen.{{Id}}(model)
        model.start()
    }
{{/each}}

    /** Makes the move a screen asked for. */
    public suspend fun go(route: {{ir.Module}}Route) {
        when (route) {
{{#each routes}}
{{#if isBack}}
            is {{ir.Module}}Route.{{Id}} -> {
                motion = null
                mutableStack.value = mutableStack.value.dropLast(1)
{{#if arrive}}
                val below = mutableStack.value.lastOrNull()
                if (below is Screen.{{to}}) below.model.send({{to}}Event.{{Arrive}})
{{/if}}
            }
{{else}}
            is {{ir.Module}}Route.{{Id}} ->
                open{{to}}({{#each params}}{{name}} = route.{{name}}, {{/each}}animation = {{#if motion}}MotionTokens.{{motion}}{{else}}null{{/if}})
{{/if}}
{{/each}}
        }
    }
}

/**
 * The feature on screen: Navigation Compose shows the top of the flow's stack.
 * The stack moves only through the routes of the IR; the navigation follows it, never the other way.
 */
@Composable
public fun {{ir.Module}}FlowView(flow: {{ir.Module}}Flow, modifier: Modifier = Modifier) {
    val stack by flow.stack.collectAsStateWithLifecycle()
    val navigation = rememberNavController()
{{#each entries}}
{{#if @first}}
    LaunchedEffect(flow) {
        if (flow.stack.value.isEmpty()) flow.start{{Id}}()
    }
{{/if}}
{{/each}}
    LaunchedEffect(stack.size) {
        var shown = navigation.currentBackStackEntry?.arguments?.getInt(INDEX) ?: 0
        while (shown < stack.size - 1) {
            shown += 1
            navigation.navigate("screen/$shown")
        }
        while (shown > maxOf(stack.size - 1, 0)) {
            shown -= 1
            navigation.popBackStack()
        }
    }
    NavHost(
        navController = navigation,
        startDestination = "screen/{$INDEX}",
        modifier = modifier,
        enterTransition = { fadeIn(flow.motion ?: snap()) },
        exitTransition = { fadeOut(flow.motion ?: snap()) },
        popEnterTransition = { fadeIn(snap()) },
        popExitTransition = { fadeOut(snap()) }
    ) {
        composable(
            route = "screen/{$INDEX}",
            arguments = listOf(
                navArgument(INDEX) {
                    type = NavType.IntType
                    defaultValue = 0
                }
            )
        ) { entry ->
            ScreenOf(stack.getOrNull(entry.arguments?.getInt(INDEX) ?: 0))
        }
    }
    // The system's back gesture is no route of the IR, so it moves nothing. Declared after the host, it is asked first.
    BackHandler(enabled = true) {}
}

private const val INDEX: String = "index"

@Composable
private fun ScreenOf(screen: {{ir.Module}}Flow.Screen?) {
    when (screen) {
{{#each screens}}
        is {{ir.Module}}Flow.Screen.{{Id}} -> {{Id}}Screen(model = screen.model)
{{/each}}
        null -> Unit
    }
}
