{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set c = file.data %}
{# The port expression a feature's flow gets for the port `ir`. #}
{% macro port_for(ir) %}{% for alias, p in app.ports | items if p.ir == ir %}{% if p.scope == "app" %}{{ alias | escape }}{% else %}{{ alias | escape }}(){% endif %}{% endfor %}{% endmacro %}
{% macro feature_ir(alias) %}{% for r in file.requires if r.alias == alias %}{{ r.ir }}{% endfor %}{% endmacro %}
package {{ file.id | segments(".") }}

import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateListOf
{{ m.imports(file) }}import sherpa.runtime.*

/**
 * The app {{ app.name }}: its features, opened from its entry and from each other's exits,
 * over the ports it wires. A port the app holds for its life is given once; a port each
 * feature gets its own of is given as a function that makes one.
 */
public class {{ name }}Root(
{% for alias, p in app.ports | items %}
{% if p.scope == "app" %}
    private val {{ alias | escape }}: {{ p.ir | pascal }}Port,
{% else %}
    private val {{ alias | escape }}: () -> {{ p.ir | pascal }}Port,
{% endif %}
{% endfor %}
) {
    /** An open feature. */
    public sealed interface Feature {
{% for f in c.features %}
{% if not loop.first %}

{% endif %}
        /** The feature {{ f.feature }}. */
        public class {{ f.feature | pascal }}(public val flow: {{ feature_ir(f.feature) | pascal }}Flow) : Feature
{% endfor %}
    }

    private val opened = mutableStateListOf<Feature>()

    /** The open features, the first at the bottom. */
    public val features: List<Feature> get() = opened

    /** Opens the app at its entry. */
    public suspend fun start() {
{% for f in c.features if c.entry.to is startingwith(f.feature ~ ".") %}
        {{ f.feature | camel | escape }}(entry = {{ c.entry.to[(f.feature | length) + 1:] | literal }})
{% endfor %}
    }

    /** Leaves the feature on top, back to the one below it. */
    public fun back() {
        if (opened.size > 1) opened.removeLastOrNull()
    }
{% for f in c.features %}
{% set fir = feature_ir(f.feature) %}

    /** A new flow of {{ f.feature }}, on top of the open features, not yet started. */
    public fun attach{{ f.feature | pascal }}(): {{ fir | pascal }}Flow {
        val flow =
            {{ fir | pascal }}Flow(
{% for pf in project.files if pf.id == fir %}
{% for r in pf.requires if r.kind == "port" %}
                {{ r.alias | escape }} = {{ port_for(r.ir) }},
{% endfor %}
{% endfor %}
                onExit = ::leave{{ f.feature | pascal }},
            )
        opened.add(Feature.{{ f.feature | pascal }}(flow))
        return flow
    }

    /** Opens {{ f.feature }} at its entry [entry]. */
    public suspend fun {{ f.feature | camel | escape }}(entry: String) {
        attach{{ f.feature | pascal }}().enter(entry)
    }

{% set links = c.navigation | default([]) | selectattr("from", "startingwith", f.feature ~ ".") | list %}
{% if links %}
    private suspend fun leave{{ f.feature | pascal }}(exit: {{ fir | pascal }}Exit) {
{% for l in links %}
{% for g in c.features if l.to is startingwith(g.feature ~ ".") %}
        if (exit is {{ fir | pascal }}Exit.{{ l.from[(f.feature | length) + 1:] | pascal | escape }}) {
            {{ g.feature | camel | escape }}(entry = {{ l.to[(g.feature | length) + 1:] | literal }})
        }
{% endfor %}
{% endfor %}
    }
{% else %}
    /** The app wires no exit of {{ f.feature }}. */
    @Suppress("UNUSED_PARAMETER")
    private fun leave{{ f.feature | pascal }}(exit: {{ fir | pascal }}Exit): Unit = Unit
{% endif %}
{% endfor %}

    public companion object {
        /**
         * The root over the implementations people wrote, each made by its module's factory in its
         * port's package and held to the time limits of its IR.
         */
        public fun live(environment: SherpaEnvironment): {{ name }}Root =
            {{ name }}Root(
{% for alias, p in app.ports | items %}
{% set made %}{% if p.module is defined %}Timed{{ p.ir | pascal }}Port(make{{ p.ir | pascal }}(environment)){% else %}Default{{ p.ir | pascal }}Port(){% endif %}{% endset %}
{% if p.scope == "feature" %}
                {{ alias | escape }} = { {{ made }} },
{% else %}
                {{ alias | escape }} = {{ made }},
{% endif %}
{% endfor %}
            )
    }
}

/** {{ app.name }} on screen: the feature on top. */
@Composable
public fun {{ name }}RootView(root: {{ name }}Root) {
    LaunchedEffect(root) { if (root.features.isEmpty()) root.start() }
    when (val top = root.features.lastOrNull()) {
{% for f in c.features %}
        is {{ name }}Root.Feature.{{ f.feature | pascal }} -> {{ feature_ir(f.feature) | pascal }}FlowView(top.flow) {}
{% endfor %}
        null -> CircularProgressIndicator()
    }
}
