package app.petcompanion.anim

import android.animation.ValueAnimator

/** Runs one motion from 0 to 1 and then stops by itself, so a resting pet draws nothing. */
internal class MotionPlayer(
    private val frame: (Float) -> Unit,
) {
    private var running: ValueAnimator? = null

    /** Starts a motion in place of the one before. */
    fun play(millis: Long) {
        stop()
        frame(0f)
        // Someone who turned animations off sees a still pet in the right pose.
        if (!ValueAnimator.areAnimatorsEnabled()) return
        val animator = ValueAnimator.ofFloat(0f, 1f)
        animator.duration = millis
        animator.addUpdateListener { frame(it.animatedValue as Float) }
        animator.start()
        running = animator
    }

    /** Stops where it is. */
    fun stop() {
        running?.cancel()
        running = null
    }
}
