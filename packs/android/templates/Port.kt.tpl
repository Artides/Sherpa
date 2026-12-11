{{header}}
package generated.{{ir.package}}

{{#each requires}}
import generated.{{package}}.*
{{/each}}

/**
 * {{description}}
 * A module that people own implements it. This file is generated: change the port IR instead.
 */
public interface {{ir.Port}} {
{{#each operations}}
    /** {{description}} */
    public suspend fun {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{ir.Port}}Result<{{outputNative}}>
{{/each}}
}

/** The errors of {{ir.Port}}. An operation fails with nothing else. */
public enum class {{ir.Port}}Error(public val id: String) {
{{#each errors}}
    /** {{description}} */
    {{Id}}("{{id}}"),
{{/each}}
}

/** What an operation of {{ir.Port}} gives: its value, or one of the errors the port declares. */
public sealed interface {{ir.Port}}Result<out T> {
    public data class Ok<T>(public val value: T) : {{ir.Port}}Result<T>

    public data class Failed(public val error: {{ir.Port}}Error) : {{ir.Port}}Result<Nothing>
}
