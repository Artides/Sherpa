{{header}}
package generated.{{ir.package}}.library

import generated.{{ir.package}}.{{app.Module}}Root
{{#each library.ports}}
import generated.{{package}}.{{Port}}
import generated.{{package}}.{{Port}}Environment
{{#unless module}}
import generated.{{package}}.Default{{Port}}
{{/unless}}
{{/each}}
{{#each library.owned}}
import {{moduleName}}.{{factory}}
{{/each}}
import java.io.File

/** What the consuming app gives the library: where its modules keep their files, how they ask for a capability, the context. */
public class SherpaEnvironment(
    public val files: File,
    public val request: suspend (String) -> Boolean,
    public val platform: Any?,
)

/**
 * The ports a consuming app may implement itself. Each one it leaves out is made by the module the library ships; an
 * implementation of its own passes the port's contract, which the library ships as {Port}Contract.
 */
public class {{app.Module}}Overrides(
{{#each library.ports}}
    public val {{as}}: {{Port}}? = null,
{{/each}}
)

/** The library's one wiring entry: every port made by its module, or by the consuming app where it overrides one. */
public fun make{{app.Module}}(
    environment: SherpaEnvironment,
    overrides: {{app.Module}}Overrides = {{app.Module}}Overrides(),
): {{app.Module}}Root = {{app.Module}}Root(
{{#each library.ports}}
{{#if module}}
    {{as}} = overrides.{{as}} ?: {{factory}}({{Port}}Environment(environment.files, environment.request, environment.platform)),
{{else}}
    {{as}} = overrides.{{as}} ?: Default{{Port}}(),
{{/if}}
{{/each}}
)
