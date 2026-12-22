package app.petcompanion.pet

import android.content.Context
import android.os.VibrationEffect
import android.os.Vibrator

/** Plays the vibration the core asked for (F-14). The core already checked settings and do not disturb. */
class PetTouchFeel(
    context: Context,
) {
    private val vibrator = context.getSystemService(Vibrator::class.java)

    private var played = 0L

    /** Plays what goes with [shown] once, however many screens draw it. */
    fun play(shown: Shown) {
        if (shown.number <= played) return
        played = shown.number
        val effect = effectFor(shown.view.haptic)
        if (effect != null && vibrator?.hasVibrator() == true) {
            vibrator.vibrate(effect)
        }
    }

    private fun effectFor(haptic: String): VibrationEffect? =
        when (haptic) {
            "soft" -> VibrationEffect.createOneShot(18, 60)
            "purr" -> VibrationEffect.createWaveform(longArrayOf(0, 50, 60, 50, 60, 50), intArrayOf(0, 40, 0, 40, 0, 40), -1)
            else -> null
        }
}
