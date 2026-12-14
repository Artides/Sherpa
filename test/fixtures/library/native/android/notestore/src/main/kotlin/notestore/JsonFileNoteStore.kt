package notestore

import generated.notes.domain.Note
import generated.notes.notestore.NoteStore
import generated.notes.notestore.NoteStoreError
import generated.notes.notestore.NoteStoreResult
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.UUID
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * Keeps the notes in one JSON file on the device, most recently stored first.
 *
 * @param directory where the file lives; an app passes its `filesDir`.
 */
internal class JsonFileNoteStore(directory: File) : NoteStore {
    private val file = File(directory, "notes.json")
    private val lock = Mutex()
    private val notes = ListSerializer(Note.serializer())

    override suspend fun list(): NoteStoreResult<List<Note>> = lock.withLock {
        when (val stored = read()) {
            null -> NoteStoreResult.Failed(NoteStoreError.Unavailable)
            else -> NoteStoreResult.Ok(stored)
        }
    }

    override suspend fun save(note: Note): NoteStoreResult<Note> = lock.withLock {
        val stored = read() ?: return@withLock NoteStoreResult.Failed(NoteStoreError.Unavailable)
        val saved = if (note.id.isEmpty()) note.copy(id = UUID.randomUUID().toString()) else note
        if (write(listOf(saved) + stored.filter { it.id != saved.id })) {
            NoteStoreResult.Ok(saved)
        } else {
            NoteStoreResult.Failed(NoteStoreError.Unavailable)
        }
    }

    /** The stored notes; null when the file cannot be read. */
    private fun read(): List<Note>? {
        if (!file.exists()) return emptyList()
        return try {
            Json.decodeFromString(notes, file.readText())
        } catch (_: IOException) {
            null
        } catch (_: SerializationException) {
            null
        }
    }

    /**
     * Replaces the file in one move, so a reader never sees half of it. The new bytes are on the disk before the
     * move: without that, a power loss just after a save could leave the file empty, and with it every note.
     */
    private fun write(all: List<Note>): Boolean = try {
        file.parentFile?.mkdirs()
        val draft = File(file.parentFile, "${file.name}.tmp")
        FileOutputStream(draft).use { out ->
            out.write(Json.encodeToString(notes, all).toByteArray(Charsets.UTF_8))
            out.fd.sync()
        }
        Files.move(draft.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
        true
    } catch (_: IOException) {
        false
    }
}
