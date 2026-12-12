{{header}}
package generated.{{ir.package}}

/**
 * Where a neutral hook is called: the hook, its screen, and the node or the moment it is attached to.
 * A hook gets nothing else: no view model, no state, no way to send an event. It may change how something
 * looks or moves, never what the IR observes.
 */
public data class {{ir.Module}}HookContext(
    public val hook: String,
    public val screen: String,
    public val node: String?,
    public val moment: String?,
)

/** The body of a neutral hook. */
public typealias {{ir.Module}}Hook = ({{ir.Module}}HookContext) -> Unit

/**
 * The neutral hooks of {{ir.id}}. Each does nothing until the host installs a body people wrote
 * under native/android/hooks/{{ir.Module}}/.
 */
public object {{ir.Module}}Hooks {
{{#each hooks}}
    /** {{description}} Attached to {{#if onNode}}the node {{node}}{{else}}{{on}}{{/if}} of {{screen}}. */
    public var {{name}}: {{ir.Module}}Hook = {}

{{/each}}
}
