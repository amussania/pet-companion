package app.petcompanion

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import androidx.core.content.ContextCompat
import app.petcompanion.flow.Phone
import app.petcompanion.overlay.OverlayService
import app.petcompanion.reminders.Notices
import app.petcompanion.reminders.ReminderScheduler

/** The real phone behind [Phone]. */
class AndroidPhone(
    private val app: Context,
    private val reminders: ReminderScheduler,
) : Phone {
    override fun canDrawOverApps(): Boolean = Settings.canDrawOverlays(app)

    override fun mayNotify(): Boolean = mayNotify(app)

    override fun showOverlay() = OverlayService.start(app)

    override fun hideOverlay() = OverlayService.stop(app)

    override suspend fun planReminders() = reminders.plan()

    override fun clearReminder() = Notices(app).clearReminder()

    override fun cancelReminders() = reminders.cancel()
}

/** Whether Android lets this app show notifications. Before Android 13 no question is needed. */
fun mayNotify(context: Context): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
