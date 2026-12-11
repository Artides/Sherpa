package notestore

import generated.notes.notestore.NoteStoreContract
import java.nio.file.Files
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertFalse
import org.junit.Test

/**
 * Runs the calls sherpa generated from the port IR and prints what the store did.
 * `sherpa gate run G3 notes.note-store --target android` reads the lines and checks the postconditions of the IR.
 */
class ContractTest {
    @Test
    fun test_contract() = runTest {
        val lines = NoteStoreContract.observe { JsonFileNoteStore(Files.createTempDirectory("notestore").toFile()) }
        assertFalse(lines.isEmpty())
        lines.forEach(::println)
    }
}
