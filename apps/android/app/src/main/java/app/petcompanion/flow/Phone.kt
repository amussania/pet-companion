package app.petcompanion.flow

/** The parts of the phone the screens' logic needs. A small interface, so tests need no phone. */
interface Phone {
    /** Whether the person let the pet over other apps, in Android's settings. */
    fun canDrawOverApps(): Boolean

    /** Whether notifications are allowed. */
    fun mayNotify(): Boolean

    /** Puts the pet over other apps. */
    fun showOverlay()

    /** Takes the pet, and every window of ours, off other apps. */
    fun hideOverlay()

    /** Sets the alarm for the next reminder the core planned. */
    suspend fun planReminders()

    /** Takes away a reminder that is still showing. */
    fun clearReminder()

    /** Cancels that alarm. */
    fun cancelReminders()
}
