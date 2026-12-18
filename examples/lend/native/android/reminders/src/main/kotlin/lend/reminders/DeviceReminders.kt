package lend.reminders

import android.Manifest
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import app.runtime.AppEnvironment
import java.time.LocalTime
import java.time.ZoneId
import lend.device.reminders.R
import lend.domain.Loan
import lend.domain.LoanStatus

/**
 * The reminders of lend.reminders for [environment]: alarms that show a notification at 09:00
 * on a loan's due date, or under tests a list kept in memory.
 */
public fun makeLendReminders(environment: AppEnvironment): LendRemindersPort {
    if (environment.testing) return RemindersInMemory()
    val context = environment.context as? Context ?: return RemindersInMemory()
    return PhoneReminders(context.applicationContext)
}

/** Whether a loan still has its thing out, so a reminder makes sense. */
private fun Loan.isOpen(): Boolean = status == LoanStatus.Lent || status == LoanStatus.Due

/** Under tests: the reminders asked for, by loan ID, and nothing shown. */
private class RemindersInMemory : LendRemindersPort {
    private val scheduled = mutableSetOf<String>()

    override suspend fun schedule(loan: Loan): Boolean {
        if (!loan.isOpen()) return false
        synchronized(scheduled) { scheduled += loan.id }
        return true
    }

    override suspend fun cancel(loanId: String) {
        synchronized(scheduled) { scheduled -= loanId }
    }
}

/** The phone's alarms and notifications. */
private class PhoneReminders(private val context: Context) : LendRemindersPort {
    override suspend fun schedule(loan: Loan): Boolean {
        if (!loan.isOpen() || !mayNotify()) return false
        val zone = ZoneId.systemDefault()
        val at = loan.dueOn.atZone(zone).toLocalDate().atTime(REMIND_AT).atZone(zone).toInstant()
        val alarms = context.getSystemService(AlarmManager::class.java) ?: throw LendRemindersException(LendRemindersError.Unavailable)
        try {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at.toEpochMilli(), pending(loan.id, loan.thing, loan.friend.name))
        } catch (e: SecurityException) {
            throw LendRemindersException(LendRemindersError.Unavailable)
        }
        return true
    }

    override suspend fun cancel(loanId: String) {
        val alarms = context.getSystemService(AlarmManager::class.java) ?: throw LendRemindersException(LendRemindersError.Unavailable)
        alarms.cancel(pending(loanId, thing = "", friend = ""))
    }

    /** Whether the person lets the app notify. */
    private fun mayNotify(): Boolean {
        val granted =
            Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        val manager = context.getSystemService(NotificationManager::class.java)
        return granted && manager?.areNotificationsEnabled() == true
    }

    /** The alarm of the loan [loanId]: one per loan, found again by its ID. */
    private fun pending(loanId: String, thing: String, friend: String): PendingIntent {
        val intent =
            Intent(context, DueReminderReceiver::class.java)
                .setAction(ACTION_REMIND)
                .setData(Uri.fromParts(SCHEME, loanId, null))
                .putExtra(EXTRA_THING, thing)
                .putExtra(EXTRA_FRIEND, friend)
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }
}

/** Shows the reminder of a loan when its alarm goes off. */
internal class DueReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION_REMIND) return
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        val channel =
            NotificationChannel(CHANNEL, context.getString(R.string.lend_device_reminders_channel), NotificationManager.IMPORTANCE_DEFAULT)
        manager.createNotificationChannel(channel)
        val thing = intent.getStringExtra(EXTRA_THING).orEmpty()
        val friend = intent.getStringExtra(EXTRA_FRIEND).orEmpty()
        val launch = context.packageManager.getLaunchIntentForPackage(context.packageName)
        val open = launch?.let { PendingIntent.getActivity(context, 0, it, PendingIntent.FLAG_IMMUTABLE) }
        val notification =
            Notification.Builder(context, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_popup_reminder)
                .setContentTitle(context.getString(R.string.lend_device_reminders_title, thing))
                .setContentText(context.getString(R.string.lend_device_reminders_text, friend))
                .setContentIntent(open)
                .setAutoCancel(true)
                .build()
        try {
            manager.notify(intent.data?.schemeSpecificPart.hashCode(), notification)
        } catch (e: SecurityException) {
            // The person took the permission back since the reminder was scheduled.
        }
    }
}

/** When on the due date the reminder is shown. */
private val REMIND_AT: LocalTime = LocalTime.of(9, 0)

private const val ACTION_REMIND = "lend.reminders.REMIND"
private const val SCHEME = "lend-loan"
private const val EXTRA_THING = "thing"
private const val EXTRA_FRIEND = "friend"
private const val CHANNEL = "lend-loans-due"
