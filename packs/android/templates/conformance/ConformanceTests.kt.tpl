{% set name = file.id | pascal %}
{% set impl = file.data.implementations[pack.target] if file.data.implementations is defined and pack.target in file.data.implementations else none %}
package {{ file.id | segments(".") }}.conformance

{% if impl %}
import kotlinx.coroutines.test.runTest
import {{ file.id | segments(".") }}.{{ name }}Contract
import {{ file.id | segments(".") }}.make{{ name }}
import org.junit.Test
import sherpa.runtime.SherpaEnvironment

/**
 * Runs the contract kit of {{ file.id }} against the module people wrote, {{ impl.module }}:
 * the port its factory `make{{ name }}` makes, in the port's package. Each call prints one
 * `SHERPA-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            {{ name }}Contract.run { make{{ name }}(SherpaEnvironment(testing = true)) }
        }
}
{% else %}
import org.junit.Ignore
import org.junit.Test

/** The contract kit of {{ file.id }} has no module to run against: none is written on {{ pack.target }}. */
class ConformanceTests {
    @Ignore("{{ file.id }} has no module on {{ pack.target }}")
    @Test
    fun test_contract() {
    }
}
{% endif %}
