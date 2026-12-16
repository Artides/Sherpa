{{header}}
package generated.{{ir.package}}

/** The errors of the feature. A use case fails with nothing else. */
public enum class {{ir.Module}}Error(public val id: String) {
{{#each errors}}
    /** {{description}} */
    {{Id}}("{{id}}"),
{{/each}}
}

/** What a use case gives: its value, or one of the errors of the feature. */
public sealed interface {{ir.Module}}Result<out T> {
    public data class Success<T>(public val value: T) : {{ir.Module}}Result<T>

    public data class Failure(public val error: {{ir.Module}}Error) : {{ir.Module}}Result<Nothing>
}
