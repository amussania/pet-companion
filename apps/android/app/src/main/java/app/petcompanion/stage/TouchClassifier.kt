package app.petcompanion.stage

import kotlin.math.abs
import kotlin.math.hypot

/** What a finger on the pet meant. */
sealed interface Touch {
    /** A short tap. */
    data object Tap : Touch

    /** A stroke across the pet. */
    data object Stroke : Touch

    /** Press and hold. */
    data object PickUp : Touch

    /** The lifted pet moved with the finger. */
    data class Carry(
        val dx: Float,
        val dy: Float,
    ) : Touch

    /** The finger let go of a lifted pet. */
    data object Drop : Touch
}

/**
 * Tells taps, strokes and press-and-hold apart. Whatever interrupts a touch, a lifted pet is
 * always put down again.
 */
class TouchClassifier(
    private val slop: Float,
    private val strokeLength: Float,
) {
    private enum class State { IDLE, DOWN, STROKING, HELD }

    private var state = State.IDLE
    private var startX = 0f
    private var startY = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var travelled = 0f

    /** A finger came down. */
    fun down(
        x: Float,
        y: Float,
    ) {
        state = State.DOWN
        startX = x
        startY = y
        lastX = x
        lastY = y
        travelled = 0f
    }

    /** The press-and-hold time passed with the finger still down. */
    fun heldLongEnough(): Touch? {
        if (state != State.DOWN) return null
        state = State.HELD
        return Touch.PickUp
    }

    /** The finger moved. */
    fun move(
        x: Float,
        y: Float,
    ): Touch? {
        val dx = x - lastX
        val dy = y - lastY
        lastX = x
        lastY = y
        return when (state) {
            State.IDLE -> null
            State.HELD -> Touch.Carry(dx, dy)
            State.DOWN, State.STROKING -> stroke(x, y, abs(hypot(dx, dy)))
        }
    }

    /** The finger lifted, or with [cancelled] the system took the touch away. */
    fun up(cancelled: Boolean = false): Touch? {
        val before = state
        state = State.IDLE
        return when {
            before == State.HELD -> Touch.Drop
            before == State.DOWN && !cancelled -> Touch.Tap
            else -> null
        }
    }

    private fun stroke(
        x: Float,
        y: Float,
        step: Float,
    ): Touch? {
        if (state == State.DOWN && hypot(x - startX, y - startY) <= slop) return null
        state = State.STROKING
        travelled += step
        if (travelled < strokeLength) return null
        travelled = 0f
        return Touch.Stroke
    }
}
