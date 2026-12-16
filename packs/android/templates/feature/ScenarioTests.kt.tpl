{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
package {{ file.id | segments(".") }}

import kotlinx.coroutines.test.runTest
{{ m.imports(file) }}import org.junit.Test
import sherpa.runtime.testing.Script
import sherpa.runtime.testing.Vectors
import sherpa.runtime.testing.replay

/**
 * The scenarios of {{ file.id }}, replayed step by step from the vectors. Each step prints one
 * `SHERPA-OBSERVED` line; the engine compares them with what the interpreter recorded.
 */
class ScenarioTests {
{% for sc in file.data.scenarios | default([]) %}
    @Test
    fun test_{{ sc.id }}() = scenario({{ sc.id | literal }})

{% endfor %}
    private fun scenario(id: String) =
        runTest {
            val script = Script()
            val flow =
                {{ name }}Flow(
{% for r in file.requires if r.kind == "port" %}
                    {{ r.alias | escape }} = Fake{{ r.ir | pascal }}Port(script, {{ r.alias | literal }}),
{% endfor %}
                )
            replay({{ file.id | literal }}, id, Vectors.read("vectors.json"), script, flow)
        }
}
