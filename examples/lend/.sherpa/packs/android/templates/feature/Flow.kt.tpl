{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set nav = file.data.navigation %}
{# The arguments of a screen's parameters taken from the variables of the same names. #}
{% macro pass(params) %}{% for p in params %}{{ p.id | escape }} = {{ p.id | escape }}, {% endfor %}{% endmacro %}
package {{ file.id | segments(".") }}

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
{{ m.imports(file) }}import app.runtime.*

/**
 * The screens of {{ file.id }} that are open, and the moves between them, as its navigation
 * declares them. The stack moves only through the routes of the IR.
 */
public class {{ name }}Flow(
{{ m.port_params(file, "    ", "private val ") }}    private val onExit: suspend ({{ name }}Exit) -> Unit = {},
) : Replayable {
    /** An open screen with its state holder. */
    public sealed interface Screen {
        /** The screen's ID in the IR. */
        public val id: String
{% for s in file.data.screens %}

        /** The screen {{ s.id }}. */
        public class {{ s.id | pascal }}(public val model: {{ s.id | pascal }}Model) : Screen {
            override val id: String get() = {{ s.id | literal }}
        }
{% endfor %}
    }

    /** One place of the stack: a screen, and whether it was presented over the screens below. */
    public class Entry(public val id: Int, public val screen: Screen, public val modal: Boolean)

    private val entries = mutableStateListOf<Entry>()
    private var opened = 0

    /** The open screens, the first at the bottom. */
    public val stack: List<Entry> get() = entries
{% for e in nav.entries %}
{% for s in file.data.screens if s.id == e.screen %}

    /** Opens the feature at its entry {{ e.id }}. */
    public suspend fun start{{ e.id | pascal }}({{ m.params(s.params | default([])) }}) {
        open{{ s.id | pascal }}({{ pass(s.params | default([])) }}modal = false)
    }
{% endfor %}
{% endfor %}
{% for s in file.data.screens %}

    /** Opens {{ s.id }} on top of the other screens. */
    public suspend fun open{{ s.id | pascal }}({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.type | native }}, {% endfor %}modal: Boolean) {
        val model =
            {{ s.id | pascal }}Model(
{% for p in s.params | default([]) %}
                {{ p.id | escape }} = {{ p.id | escape }},
{% endfor %}
{{ m.port_pass(file, "                ") }}                navigate = ::go,
            )
        opened += 1
        entries.add(Entry(opened, Screen.{{ s.id | pascal }}(model), modal))
        model.start()
    }
{% endfor %}

    /** Makes the move a screen asked for. */
    public suspend fun go(route: {{ name }}Route) {
        when (route) {
{% for r in nav.routes %}
{% if r.kind == "back" %}
            is {{ name }}Route.{{ r.id | pascal | escape }} -> {
                entries.removeLastOrNull()
{% if r.onArrive is defined %}
{% for s in file.data.screens if s.id == r.to %}
                (entries.lastOrNull()?.screen as? Screen.{{ s.id | pascal }})?.model?.send({{ s.id | pascal }}Event.{{ r.onArrive.event | pascal | escape }})
{% endfor %}
{% endif %}
            }
{% else %}
{% for s in file.data.screens if s.id == r.to %}
            is {{ name }}Route.{{ r.id | pascal | escape }} ->
                open{{ s.id | pascal }}({% for p in s.params | default([]) %}{{ p.id | escape }} = route.{{ p.id | escape }}, {% endfor %}modal = {{ "true" if r.kind == "modal" else "false" }})
{% endfor %}
{% endif %}
{% endfor %}
{% for x in nav.exits | default([]) %}
            is {{ name }}Route.{{ x.id | pascal | escape }} ->
                onExit({{ name }}Exit.{{ x.id | pascal | escape }}{% if x.params | default([]) %}({% for p in x.params %}{{ p.id | escape }} = route.{{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %}){% endif %})
{% endfor %}
        }
    }

    /** Opens the entry [entry] when it takes no argument; false otherwise. */
    public suspend fun enter(entry: String): Boolean {
        when (entry) {
{% for e in nav.entries %}
{% for s in file.data.screens if s.id == e.screen and not s.params | default([]) %}
            {{ e.id | literal }} -> start{{ e.id | pascal }}()
{% endfor %}
{% endfor %}
            else -> return false
        }
        return true
    }

    override suspend fun testStart(screen: String, with: JsonElement): Boolean {
        when (screen) {
{% for s in file.data.screens %}
{% if s.params | default([]) %}
            {{ s.id | literal }} -> {
{% for p in s.params %}
                val {{ p.id | escape }} = Wire.decode<{{ p.type | native }}>(with.at({{ p.id | literal }})) { return false }
{% endfor %}
                open{{ s.id | pascal }}({{ pass(s.params) }}modal = false)
            }
{% else %}
            {{ s.id | literal }} -> open{{ s.id | pascal }}(modal = false)
{% endif %}
{% endfor %}
            else -> return false
        }
        return true
    }

    override suspend fun testSend(event: String, with: JsonElement): Boolean {
        when (val top = entries.lastOrNull()?.screen) {
{% for s in file.data.screens %}
            is Screen.{{ s.id | pascal }} -> top.model.send({{ s.id | pascal }}Event.decoded(event, with) ?: return false)
{% endfor %}
            null -> return false
        }
        return true
    }

    override fun testObserved(): Map<String, JsonElement> {
        val screens = JsonArray(entries.map { JsonPrimitive(it.screen.id) })
        val observed = mutableMapOf<String, JsonElement>("stack" to screens)
        // With no screen open, the flow shows nothing: the vectors record no screen, no state and
        // empty members.
        val top =
            entries.lastOrNull()?.screen ?: return observed.apply {
                put("screen", JsonNull)
                put("state", JsonNull)
                put("fields", JsonObject(emptyMap()))
                put("derived", JsonObject(emptyMap()))
                put("visible", JsonObject(emptyMap()))
            }
        observed +=
            when (top) {
{% for s in file.data.screens %}
                is Screen.{{ s.id | pascal }} -> top.model.testObserved()
{% endfor %}
            }
        observed["screen"] = JsonPrimitive(top.id)
        return observed
    }
}

/**
 * {{ file.id }} on screen: the screen on top of each layer of the flow, a layer being the screens
 * from the bottom, or from one presented over the others, up to the next one presented. [start]
 * opens the flow when it has no screen.
 */
@Composable
public fun {{ name }}FlowView(flow: {{ name }}Flow, start: suspend ({{ name }}Flow) -> Unit) {
    LaunchedEffect(flow) { if (flow.stack.isEmpty()) start(flow) }
    val stack = flow.stack
    val layers = stack.indices.filter { it == 0 || stack[it].modal }
    layers.forEachIndexed { layer, _ ->
        val top = stack[(layers.getOrNull(layer + 1) ?: stack.size) - 1]
        if (layer == 0) {
            {{ name }}Screen(top)
        } else {
            val properties =
                DialogProperties(
                    dismissOnBackPress = false,
                    dismissOnClickOutside = false,
                    usePlatformDefaultWidth = false,
                )
            Dialog(onDismissRequest = {}, properties = properties) { {{ name }}Screen(top) }
        }
    }
}

@Composable
private fun {{ name }}Screen(entry: {{ name }}Flow.Entry) {
    key(entry.id) {
        when (val screen = entry.screen) {
{% for s in file.data.screens %}
            is {{ name }}Flow.Screen.{{ s.id | pascal }} -> {{ s.id | pascal }}View(screen.model)
{% endfor %}
        }
    }
}
