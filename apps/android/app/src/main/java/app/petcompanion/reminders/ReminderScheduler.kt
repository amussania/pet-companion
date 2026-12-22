package app.petcompanion.reminders

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import app.petcompanion.core.PetException
import app.petcompanion.pet.PetHost

/** Sets one loose alarm for the time the core named. The core owns the cap and the quiet hours (rule 3). */
class ReminderScheduler(
    private val context: Context,
    private val pets: PetHost,
) {
    private val alarms = context.getSystemService(AlarmManager::class.java)

    /** Asks the core when to look next and sets the alarm. It never wakes a sleeping phone. */
    suspend fun plan() {
        val next =
            try {
                pets.ask { core, now -> core.nextReminderCheck(now) }
            } catch (_: PetException) {
                null
            }
        if (next == null) cancel() else alarms.set(AlarmManager.RTC, next * 1_000L, alarm())
    }

    /** Cancels the alarm. */
    fun cancel() = alarms.cancel(alarm())

    private fun alarm(): PendingIntent {
        val intent = Intent(context, ReminderReceiver::class.java).setAction(ReminderReceiver.CHECK)
        return PendingIntent.getBroadcast(context, 3, intent, PendingIntent.FLAG_IMMUTABLE)
    }
}
