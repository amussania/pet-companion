package app.petcompanion.pet

import android.app.NotificationManager
import android.content.Context
import app.petcompanion.core.Moment
import java.util.TimeZone

/** What the core needs to know about right now, from plain values. */
fun momentOf(
    nowMillis: Long,
    offsetMillis: Int,
    doNotDisturb: Boolean,
): Moment = Moment(Math.floorDiv(nowMillis, 1_000L), offsetMillis / 1_000, doNotDisturb)

/** Right now on this phone, in its own time zone. Reading do not disturb needs no permission. */
fun phoneMoment(context: Context): Moment {
    val now = System.currentTimeMillis()
    val filter = context.getSystemService(NotificationManager::class.java).currentInterruptionFilter
    val quiet =
        filter != NotificationManager.INTERRUPTION_FILTER_ALL &&
            filter != NotificationManager.INTERRUPTION_FILTER_UNKNOWN
    return momentOf(now, TimeZone.getDefault().getOffset(now), quiet)
}
