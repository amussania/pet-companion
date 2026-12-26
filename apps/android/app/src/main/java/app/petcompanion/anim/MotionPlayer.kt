package app.petcompanion.anim

/** Runs one motion from 0 to 1 and then stops by itself, so a resting pet draws nothing. */
internal class MotionPlayer(
    private val clock: StepClock = PhoneClock,
    private val frame: (Float) -> Unit,
) {
    private val steps = Steps(clock)

    /** Starts a motion in place of the one before. */
    fun play(millis: Long) {
        stop()
        // Someone who turned animations off sees a still pet in the right pose.
        if (clock.moving) steps.run(millis, frame) else frame(0f)
    }

    /** Stops where it is. */
    fun stop() {
        steps.stop()
    }
}
