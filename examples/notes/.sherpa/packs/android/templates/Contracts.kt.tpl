{{header}}
package generated.{{ir.package}}

{{#each requires}}
import generated.{{package}}.*
{{/each}}
import kotlinx.coroutines.flow.StateFlow

/** Where the feature can go. A screen asks for a route; the flow makes the move. */
public sealed interface {{ir.Module}}Route {
{{#each routes}}
    /** {{description}} */
{{#if hasParams}}
    public data class {{Id}}({{#each params sep=", "}}public val {{name}}: {{typeNative}}{{/each}}) : {{ir.Module}}Route
{{else}}
    public data object {{Id}} : {{ir.Module}}Route
{{/if}}

{{/each}}
}
{{#each screens}}

/** The states of the screen {{id}}. */
public enum class {{Id}}Phase(public val id: String) {
{{#each states}}
    /** {{description}} */
    {{Id}}("{{id}}"),
{{/each}}
}

/** The events of the screen {{id}}. */
public sealed interface {{Id}}Event {
{{#each events}}
    /** {{description}} */
{{#if params}}
    public data class {{Id}}({{#each params sep=", "}}public val {{name}}: {{typeNative}}{{/each}}) : {{Owner}}Event
{{else}}
    public data object {{Id}} : {{Owner}}Event
{{/if}}

{{/each}}
}

/** The nodes of the view of the screen {{id}}, in document order. The id is the test tag of the node. */
public enum class {{Id}}Node(public val id: String) {
{{#each nodes}}
    {{Id}}("{{id}}"),
{{/each}}
}

/** Everything the view of the screen {{id}} shows, at one moment. */
public data class {{Id}}State(
    public val phase: {{Id}}Phase,
{{#each fields}}
    /** {{description}} */
    public val {{name}}: {{typeNative}},
{{/each}}
{{#each derived}}
    /** {{description}} */
    public val {{name}}: {{typeNative}},
{{/each}}
    /** The nodes that are shown. */
    public val visible: Set<{{Id}}Node>,
    /** The nodes the user can act on. */
    public val enabled: Set<{{Id}}Node>,
)

/** What the state holder of the screen {{id}} gives its view and its tests. */
public interface {{Id}}Modeling {
    public val state: StateFlow<{{Id}}State>

    /** Enters the initial state and runs what it runs on entry. */
    public suspend fun start()

    /** Handles one event to the end: assignments, use cases and their result events, navigation. */
    public suspend fun send(event: {{Id}}Event)
}
{{/each}}
