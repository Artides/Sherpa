package lend.loanstore

import android.content.Context
import app.runtime.AppEnvironment
import app.runtime.Wire
import app.runtime.at
import java.io.File
import java.io.IOException
import java.time.Instant
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonObject
import lend.domain.Friend
import lend.domain.Loan
import lend.domain.LoanLifecycle
import lend.domain.LoanStatus

/**
 * The loan store of lend.loan-store for [environment]: one JSON file in the app's private
 * folder, or under tests the same store kept in memory, whose new IDs count up from 1.
 */
public fun makeLendLoanStore(environment: AppEnvironment): LendLoanStorePort {
    if (environment.testing) return KeptLoans(MemoryShelf(), CountingIds())
    val context = environment.context as? Context ?: throw IllegalArgumentException("the loan store needs the app's Context")
    return KeptLoans(FileShelf(File(context.filesDir, FILE))) { UUID.randomUUID().toString() }
}

/** Everything the store keeps. */
private data class Contents(val loans: List<Loan>, val friends: List<Friend>)

/** Where the contents are kept between calls; [IOException] when they cannot be. */
private interface Shelf {
    fun read(): Contents

    fun write(contents: Contents)
}

/** Under tests: the contents in memory. */
private class MemoryShelf : Shelf {
    private var contents = Contents(emptyList(), emptyList())

    override fun read(): Contents = contents

    override fun write(contents: Contents) {
        this.contents = contents
    }
}

/** The contents in [file], written whole to a new file that then takes its place. */
private class FileShelf(private val file: File) : Shelf {
    override fun read(): Contents {
        if (!file.exists()) return Contents(emptyList(), emptyList())
        return try {
            val all = Wire.parse(file.readText())
            Contents(Wire.decode<List<Loan>>(all.at("loans")), Wire.decode<List<Friend>>(all.at("friends")))
        } catch (e: SerializationException) {
            throw IOException("the store's file cannot be read", e)
        } catch (e: IllegalArgumentException) {
            throw IOException("the store's file cannot be read", e)
        }
    }

    override fun write(contents: Contents) {
        val all = JsonObject(mapOf("loans" to Wire.json(contents.loans), "friends" to Wire.json(contents.friends)))
        val next = File(file.parentFile, file.name + ".next")
        next.writeText(Wire.line(all))
        if (!next.renameTo(file)) throw IOException("the store's file cannot be replaced")
    }
}

/** Under tests: new IDs L1, L2… for loans and F1, F2… for friends. */
private class CountingIds : (String) -> String {
    private var last = 0

    override fun invoke(prefix: String): String {
        last += 1
        return prefix + last
    }
}

/** The store over [shelf], one call at a time, giving each new loan or friend an ID from [newId]. */
private class KeptLoans(private val shelf: Shelf, private val newId: (String) -> String) : LendLoanStorePort {
    private val lock = Mutex()

    override suspend fun listLoans(): List<Loan> =
        kept {
            // A lent loan whose due date has come is due (the loan's life; on the due date itself
            // it is due). Due ones first, then by due date, then by the thing's name.
            val now = Instant.now()
            val contents = shelf.read()
            val loans =
                contents.loans.map { loan ->
                    if (loan.status == LoanStatus.Lent && !loan.dueOn.isAfter(now)) {
                        LoanLifecycle.apply(LoanLifecycle.Event.ReachDue, loan) ?: loan
                    } else {
                        loan
                    }
                }
            if (loans != contents.loans) shelf.write(contents.copy(loans = loans))
            loans.sortedWith(
                compareBy<Loan> { it.status != LoanStatus.Due }
                    .thenBy { it.dueOn }
                    .thenBy(String.CASE_INSENSITIVE_ORDER) { it.thing },
            )
        }

    override suspend fun saveLoan(loan: Loan): Loan =
        kept {
            val contents = shelf.read()
            val stored = if (loan.id == "") loan.copy(id = newId(LOAN)) else loan
            val loans = contents.loans.filter { it.id != stored.id } + stored
            shelf.write(contents.copy(loans = loans))
            stored
        }

    override suspend fun listFriends(): List<Friend> =
        kept { shelf.read().friends.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.name }) }

    override suspend fun saveFriend(friend: Friend): Friend =
        kept {
            val contents = shelf.read()
            val stored = if (friend.id == "") friend.copy(id = newId(FRIEND)) else friend
            val friends = contents.friends.filter { it.id != stored.id } + stored
            shelf.write(contents.copy(friends = friends))
            stored
        }

    /** Runs [work] alone and off the main thread; a failure to read or write is Unavailable. */
    private suspend fun <T> kept(work: () -> T): T =
        lock.withLock {
            withContext(Dispatchers.IO) {
                try {
                    work()
                } catch (e: IOException) {
                    throw LendLoanStoreException(LendLoanStoreError.Unavailable)
                }
            }
        }
}

private const val FILE = "lend-store.json"
private const val LOAN = "L"
private const val FRIEND = "F"
