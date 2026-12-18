package lend.contacts

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.provider.ContactsContract
import app.runtime.AppEnvironment
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The contact picker of lend.contacts for [environment]: the phone's own picker, or under tests
 * a picker nobody uses, which is always closed without a choice.
 */
public fun makeLendContacts(environment: AppEnvironment): LendContactsPort {
    if (environment.testing) return ClosedPicker
    val context = environment.context as? Context ?: return ClosedPicker
    return PhonePicker(context.applicationContext)
}

/** Under tests there is no person to choose: the picker is closed without a choice. */
private object ClosedPicker : LendContactsPort {
    override suspend fun pick(): Picked = throw LendContactsException(LendContactsError.Cancelled)
}

/**
 * The phone's picker, shown by [ContactPickerActivity]: it asks for access to contacts when the
 * app does not have it, then lets the person choose one contact. Only the display name and the
 * contact's lookup key leave this module.
 */
private class PhonePicker(private val context: Context) : LendContactsPort {
    override suspend fun pick(): Picked {
        val answer = CompletableDeferred<PickOutcome>()
        ContactPickerActivity.waiting = answer
        withContext(Dispatchers.Main) {
            val intent = Intent(context, ContactPickerActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(intent)
        }
        val contact =
            when (val outcome = answer.await()) {
                PickOutcome.Denied -> throw LendContactsException(LendContactsError.Denied)
                PickOutcome.Cancelled -> throw LendContactsException(LendContactsError.Cancelled)
                is PickOutcome.Chosen -> outcome.uri
            }
        return withContext(Dispatchers.IO) { read(contact) }
    }

    /** The name and lookup key of the contact at [uri]; Denied when it cannot be read. */
    private fun read(uri: Uri): Picked {
        val columns = arrayOf(ContactsContract.Contacts.DISPLAY_NAME, ContactsContract.Contacts.LOOKUP_KEY)
        val picked =
            try {
                context.contentResolver.query(uri, columns, null, null, null)?.use { row ->
                    if (row.moveToFirst()) Picked(name = row.getString(0).orEmpty(), reference = row.getString(1).orEmpty()) else null
                }
            } catch (e: SecurityException) {
                throw LendContactsException(LendContactsError.Denied)
            }
        return picked ?: throw LendContactsException(LendContactsError.Cancelled)
    }
}

/** How the picker ended. */
internal sealed interface PickOutcome {
    data object Denied : PickOutcome

    data object Cancelled : PickOutcome

    data class Chosen(val uri: Uri) : PickOutcome
}

/**
 * The invisible screen that asks for access to contacts, then shows the phone's picker and
 * hands the outcome to the waiting call.
 */
internal class ContactPickerActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return
        if (checkSelfPermission(Manifest.permission.READ_CONTACTS) == PackageManager.PERMISSION_GRANTED) {
            showPicker()
        } else {
            requestPermissions(arrayOf(Manifest.permission.READ_CONTACTS), ASK_ACCESS)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != ASK_ACCESS) return
        if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) showPicker() else finishWith(PickOutcome.Denied)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK_CONTACT) return
        val uri = data?.data
        finishWith(if (resultCode == RESULT_OK && uri != null) PickOutcome.Chosen(uri) else PickOutcome.Cancelled)
    }

    private fun showPicker() {
        startActivityForResult(Intent(Intent.ACTION_PICK, ContactsContract.Contacts.CONTENT_URI), PICK_CONTACT)
    }

    private fun finishWith(outcome: PickOutcome) {
        waiting?.complete(outcome)
        waiting = null
        finish()
    }

    internal companion object {
        /** The call waiting for the picker, if any. */
        @Volatile
        internal var waiting: CompletableDeferred<PickOutcome>? = null

        private const val ASK_ACCESS = 1
        private const val PICK_CONTACT = 2
    }
}
