{{header}}
package sherpa.consumer

{{#each library.overrides}}
{{#each requires}}
import generated.{{package}}.*
{{/each}}
import generated.{{package}}.{{Port}}
import generated.{{package}}.{{Port}}Environment
import generated.{{package}}.{{Port}}Result
{{#if module}}
import {{moduleName}}.{{factory}}
{{else}}
import generated.{{package}}.Default{{Port}}
{{/if}}
import java.io.File

/**
 * The consuming app's own {{Port}} (M17, G4's consumer check): the stub an app writes to replace a port of the library. It hands
 * each call to the module the library ships, and it passes the contract the library ships as a test kit.
 */
public class Consumer{{Port}}(files: File) : {{Port}} {
{{#if module}}
    private val inner: {{Port}} = {{factory}}({{Port}}Environment(files, { false }, null))
{{else}}
    private val inner: {{Port}} = Default{{Port}}()
{{/if}}
{{#each operations}}

    override suspend fun {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{Port}}Result<{{outputNative}}> = inner.{{name}}({{#each input sep=", "}}{{name}}{{/each}})
{{/each}}
}
{{/each}}
