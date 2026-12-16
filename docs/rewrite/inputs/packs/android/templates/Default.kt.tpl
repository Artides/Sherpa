{{header}}
package generated.{{ir.package}}

import kotlinx.serialization.json.Json
{{#each requires}}
import generated.{{package}}.*
{{/each}}

/**
 * The default of the optional port {{ir.Port}}: where no module people own implements it, it answers
 * each operation with the default the IR declares and does nothing else. It holds the contract.
 */
public class Default{{ir.Port}} : {{ir.Port}} {
{{#each operations}}
    /** {{description}} */
{{#if failsByDefault}}
    override suspend fun {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{ir.Port}}Result<{{outputNative}}> = {{ir.Port}}Result.Failed({{ir.Port}}Error.{{DefaultFails}})
{{else}}
{{#if returnsValue}}
    override suspend fun {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{ir.Port}}Result<{{outputNative}}> = {{ir.Port}}Result.Ok(Json.decodeFromString("{{defaultJson}}"))
{{else}}
    override suspend fun {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{ir.Port}}Result<{{outputNative}}> = {{ir.Port}}Result.Ok(Unit)
{{/if}}
{{/if}}

{{/each}}
}
