{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set fir = item.ir %}
{% macro alias_in_feature(ir) %}{% for pf in project.files if pf.id == fir %}{% for r in pf.requires if r.ir == ir %}{{ r.alias }}{% endfor %}{% endfor %}{% endmacro %}
package {{ file.id | segments(".") }}

import kotlinx.coroutines.test.runTest
{{ m.imports(file) }}import org.junit.Test
import sherpa.runtime.testing.Script
import sherpa.runtime.testing.Vectors
import sherpa.runtime.testing.replay

/**
 * The scenarios of {{ fir }} replayed through the app's root, with every port scripted
 * under the alias {{ fir }} gives it. Each step prints one `SHERPA-OBSERVED` line in the
 * suite `e2e:{{ item.alias }}`.
 */
class {{ item.alias | pascal }}EndToEndTests {
{% for sc in item.scenarios %}
    @Test
    fun test_{{ sc }}() = scenario({{ sc | literal }})

{% endfor %}
    private fun scenario(id: String) =
        runTest {
            val script = Script()
            val root =
                {{ name }}Root(
{% for alias, p in app.ports | items %}
{% set fa = alias_in_feature(p.ir) %}
{% set fake %}Fake{{ p.ir | pascal }}Port(script, {{ (fa if fa else alias) | literal }}){% endset %}
{% if p.scope == "feature" %}
                    {{ alias | escape }} = { {{ fake }} },
{% else %}
                    {{ alias | escape }} = {{ fake }},
{% endif %}
{% endfor %}
                )
            val vectors = Vectors.read({{ (item.alias ~ ".vectors.json") | literal }})
            replay({{ ("e2e:" ~ item.alias) | literal }}, id, vectors, script, root.attach{{ item.alias | pascal }}())
        }
}
