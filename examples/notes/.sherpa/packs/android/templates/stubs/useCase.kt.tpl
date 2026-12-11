{{header}}
package generated.{{ir.package}}

{{#each requires}}
import generated.{{package}}.*
{{/each}}

/** {{description}} */
public class {{Id}}({{#each ports sep=", "}}private val {{as}}: {{Port}}{{/each}}) {
    public suspend operator fun invoke({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{ir.Module}}Result<{{outputNative}}> = TODO("sherpa: not generated")
}
