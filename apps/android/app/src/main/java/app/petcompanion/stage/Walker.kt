package app.petcompanion.stage

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import app.petcompanion.anim.Stride
import kotlin.math.roundToInt

/**
 * Moves a point over time. Cancelling a walk never reports that it arrived. [strode] hears about every
 * frame of a walk, and gets null once it is over, however it ended.
 */
class Walker(
    private val moved: (StagePoint) -> Unit,
    private val strode: (Stride?) -> Unit,
) {
    private var running: ValueAnimator? = null

    /** Walks from [from] to [to], then calls [arrived]. */
    fun walk(
        from: StagePoint,
        to: StagePoint,
        millis: Long,
        arrived: () -> Unit,
    ) {
        stop()
        if (millis <= 0 || !ValueAnimator.areAnimatorsEnabled()) {
            moved(to)
            arrived()
            return
        }
        val animator = ValueAnimator.ofFloat(0f, 1f)
        animator.duration = millis
        animator.addUpdateListener {
            val p = it.animatedValue as Float
            moved(StagePoint(between(from.x, to.x, p), between(from.y, to.y, p)))
            strode(Stride(to.x - from.x, p, millis))
        }
        animator.addListener(
            object : AnimatorListenerAdapter() {
                override fun onAnimationEnd(animation: Animator) {
                    // A cancelled walk was already forgotten by stop().
                    if (running === animation) {
                        running = null
                        strode(null)
                        arrived()
                    }
                }
            },
        )
        running = animator
        animator.start()
    }

    /** Stops where the pet is now. */
    fun stop() {
        val walk = running ?: return
        running = null
        walk.cancel()
        strode(null)
    }

    private fun between(
        a: Int,
        b: Int,
        p: Float,
    ): Int = (a + (b - a) * p).roundToInt()
}
