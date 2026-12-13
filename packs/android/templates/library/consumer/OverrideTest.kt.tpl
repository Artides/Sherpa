{{header}}
package sherpa.consumer

{{#each library.overrides}}
import generated.{{package}}.{{Port}}Contract
import kotlinx.coroutines.test.runTest
import org.junit.Test
import java.nio.file.Files

/** The contract the library ships, run on the consumer's own {{Port}}: one SHERPA-CONTRACT line per call, which the engine checks. */
public class OverrideTest {
    @Test
    public fun contract(): Unit = runTest {
        for (line in {{Port}}Contract.observe { Consumer{{Port}}(Files.createTempDirectory("consumer").toFile()) }) println(line)
    }
}
{{/each}}
