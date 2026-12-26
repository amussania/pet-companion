package app.petcompanion.stage

import app.petcompanion.anim.PhoneClock
import app.petcompanion.anim.StepClock
import app.petcompanion.anim.Steps
import app.petcompanion.anim.Stride
import kotlin.math.roundToInt

/**
 * Moves a point over time. Cancelling a walk never reports that it arrived. [strode] hears about every
 * drawing of a walk, and gets null once it is over, however it ended.
 */
class Walker(
    private val moved: (StagePoint) -> Unit,
    private val clock: StepClock = PhoneClock,
    private val strode: (Stride?) -> Unit,
) {
    private val steps = Steps(clock)

    /** Walks from [from] to [to], then calls [arrived]. */
    fun walk(
        from: StagePoint,
        to: StagePoint,
        millis: Long,
        arrived: () -> Unit,
    ) {
        stop()
        if (millis <= 0 || !clock.moving) {
            moved(to)
            arrived()
            return
        }
        steps.run(
            millis,
            step = { p ->
                moved(StagePoint(between(from.x, to.x, p), between(from.y, to.y, p)))
                strode(Stride(to.x - from.x, p, millis))
            },
            ended = {
                strode(null)
                arrived()
            },
        )
    }

    /** Stops where the pet is now. */
    fun stop() {
        if (steps.stop()) strode(null)
    }

    private fun between(
        a: Int,
        b: Int,
        p: Float,
    ): Int = (a + (b - a) * p).roundToInt()
}
