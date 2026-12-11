{{header}}
package generated.{{ir.package}}

{{#if isEnum}}
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** {{description}} */
@Serializable
public enum class {{Id}}(public val id: String) {
{{#each values}}
    /** {{description}} */
    @SerialName("{{id}}")
    {{Id}}("{{id}}"),
{{/each}}
}
{{else}}
import kotlinx.serialization.Serializable

/** {{description}} */
@Serializable
public data class {{Id}}(
{{#each fields}}
    /** {{description}} */
    public val {{name}}: {{typeNative}},
{{/each}}
)
{{/if}}
