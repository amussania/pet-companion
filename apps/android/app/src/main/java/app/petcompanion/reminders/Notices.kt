package app.petcompanion.reminders

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import app.petcompanion.MainActivity
import app.petcompanion.R
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetReminder
import app.petcompanion.mayNotify
import app.petcompanion.overlay.OverlayService
import app.petcompanion.pet.Copy

/** The app's two kinds of notification. Every PendingIntent is immutable and points inside this app. */
class Notices(
    private val context: Context,
) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    /** The notice Android needs while the pet is over other apps, with a way to send it home. */
    fun overlay(card: PetCard?): Notification {
        channel(OVERLAY, R.string.notification_channel_overlay, NotificationManager.IMPORTANCE_LOW)
        val name = card?.name.orEmpty()
        val part = if (card?.away == null) "title" else "resting"
        val key = "notification.overlay.$part.${card?.modeCode ?: "home"}"
        val title = if (card == null) context.getString(R.string.app_name) else Copy.text(context, key, name)
        val home = Intent(context, OverlayService::class.java).setAction(OverlayService.SEND_HOME)
        val sendHome = PendingIntent.getService(context, 1, home, PendingIntent.FLAG_IMMUTABLE)
        val notice = NotificationCompat.Builder(context, OVERLAY)
        notice.setSmallIcon(R.drawable.ic_pet)
        notice.setContentTitle(title)
        notice.setContentText(context.getString(R.string.notification_overlay_text))
        notice.setContentIntent(openApp())
        notice.setOngoing(true)
        notice.addAction(0, context.getString(R.string.notification_overlay_hide), sendHome)
        return notice.build()
    }

    /** A reminder the pet brings (F-20). The core has already counted it. */
    fun remind(
        card: PetCard,
        reminder: PetReminder,
    ) {
        if (!mayNotify(context)) return
        channel(REMINDERS, R.string.notification_channel_reminders, NotificationManager.IMPORTANCE_DEFAULT)
        val done = Intent(context, ReminderReceiver::class.java).setAction(ReminderReceiver.DONE)
        val doneTap = PendingIntent.getBroadcast(context, 2, done, PendingIntent.FLAG_IMMUTABLE)
        val text = Copy.text(context, reminder.textKey, card.name)
        val notice = NotificationCompat.Builder(context, REMINDERS)
        notice.setSmallIcon(R.drawable.ic_pet)
        notice.setContentTitle(Copy.text(context, "notification.pet.title.${card.modeCode}", card.name))
        notice.setContentText(text)
        notice.setStyle(NotificationCompat.BigTextStyle().bigText(text))
        notice.setContentIntent(openApp())
        notice.setAutoCancel(true)
        notice.addAction(0, context.getString(R.string.notification_pet_done), doneTap)
        manager.notify(REMINDER_ID, notice.build())
    }

    /**
     * The happy spin for a finished reminder (F-21), said quietly in the reminder's own place for a
     * few seconds. It answers the person's tap, so it is not a reminder and is not counted as one.
     */
    fun thank(card: PetCard) {
        if (!mayNotify(context)) return
        channel(REMINDERS, R.string.notification_channel_reminders, NotificationManager.IMPORTANCE_DEFAULT)
        val notice = NotificationCompat.Builder(context, REMINDERS)
        notice.setSmallIcon(R.drawable.ic_pet)
        notice.setContentTitle(Copy.text(context, "pet.does.happy_spin.${card.modeCode}", card.name))
        notice.setContentIntent(openApp())
        notice.setAutoCancel(true)
        notice.setSilent(true)
        notice.setTimeoutAfter(THANKS_MILLIS)
        manager.notify(REMINDER_ID, notice.build())
    }

    /** Takes the reminder away. */
    fun clearReminder() = manager.cancel(REMINDER_ID)

    private fun openApp(): PendingIntent =
        PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)

    private fun channel(
        id: String,
        name: Int,
        importance: Int,
    ) = manager.createNotificationChannel(NotificationChannel(id, context.getString(name), importance))

    companion object {
        /** The overlay notice's id. */
        const val OVERLAY_ID = 1
        private const val REMINDER_ID = 2
        private const val THANKS_MILLIS = 6_000L
        private const val OVERLAY = "overlay"
        private const val REMINDERS = "reminders"
    }
}
