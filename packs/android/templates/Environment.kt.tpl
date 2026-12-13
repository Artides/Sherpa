{{header}}
package generated.{{ir.package}}

import java.io.File

/**
 * What the app gives the module that implements {{ir.Port}}: a folder of its own, a way to ask the person for a
 * capability the port declares by its neutral name, and the platform's context (an Android Context) for a module
 * that needs one. The module exports `make{{ir.Port}}(environment)`, the one way the generated app makes it.
 */
public class {{ir.Port}}Environment(
    public val files: File,
    public val request: suspend (String) -> Boolean,
    public val platform: Any? = null,
)
