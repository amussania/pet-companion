package app.petcompanion.anim

import android.animation.ValueAnimator
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min

/**
 * Time between two drawings of a moving pet: about 14 a second, five for every walking step.
 *
 * QC-NOTE: this is what keeps the idle overlay cheap (docs/HERMES_QC_BRIEF.md s6, under 1% CPU), and it
 * is below that table's 60 frames a second. AV is asked in docs/OPEN_QUESTIONS.md, 2026-12-26.
 */
const val STEP_GAP_MILLIS = 72L

/** What tells the time and calls back later. Tests bring their own. */
interface StepClock {
    /** False when the person turned animations off on the phone. */
    val moving: Boolean

    /** Milliseconds, only ever going up. */
    fun now(): Long

    /** Runs [task] once, after [millis]. */
    fun later(
        millis: Long,
        task: Runnable,
    )

    /** Forgets a [task] that has not run yet. */
    fun forget(task: Runnable)
}

/** The phone's own clock, on the main thread. */
object PhoneClock : StepClock {
    private val main = Handler(Looper.getMainLooper())

    override val moving: Boolean get() = ValueAnimator.areAnimatorsEnabled()

    override fun now(): Long = SystemClock.uptimeMillis()

    override fun later(
        millis: Long,
        task: Runnable,
    ) {
        main.postDelayed(task, millis)
    }

    override fun forget(task: Runnable) = main.removeCallbacks(task)
}

/**
 * Counts from 0 to 1 over some time, a few steps a second, and then stops by itself. A
 * ValueAnimator wakes the app for every refresh of the screen; this wakes it only when there is a
 * step to show, and leaves nothing waiting once it is over.
 */
internal class Steps(
    private val clock: StepClock,
) {
    private var running: Runnable? = null

    /** Calls [step] now with 0, then every [STEP_GAP_MILLIS], last with exactly 1, and then [ended]. */
    fun run(
        millis: Long,
        step: (Float) -> Unit,
        ended: () -> Unit = {},
    ) {
        stop()
        val began = clock.now()
        val next =
            object : Runnable {
                override fun run() {
                    if (running !== this) return
                    val gone = clock.now() - began
                    if (gone >= millis) {
                        running = null
                        step(1f)
                        ended()
                        return
                    }
                    step(eased(gone.toFloat() / millis))
                    if (running === this) clock.later(min(STEP_GAP_MILLIS, millis - gone), this)
                }
            }
        running = next
        next.run()
    }

    /** Stops where it is, without an end. Returns false if nothing was running. */
    fun stop(): Boolean {
        val task = running ?: return false
        running = null
        clock.forget(task)
        return true
    }
}

/** Starts and ends gently: the same curve Android's own animators use. */
internal fun eased(p: Float): Float = (cos((p + 1) * PI) / 2 + 0.5).toFloat()
