package app.petcompanion.anim

import kotlin.math.PI
import kotlin.math.abs

/** Decides whether a pose is worth drawing: not if nothing would move by as much as a pixel. */
internal class Redraw {
    private var drawn: Pose? = null

    /**
     * Whether to draw [pose] for a pet of [unit] pixels, and if so remembers it. The [last] pose of a
     * motion is always drawn unless it is there already, so the pet rests exactly in it.
     */
    fun needed(
        pose: Pose,
        unit: Int,
        last: Boolean,
    ): Boolean {
        val before = drawn
        if (before == pose) return false
        if (before != null && !last && farthestMove(before, pose) * unit < 1f) return false
        drawn = pose
        return true
    }

    /** The next pose is drawn whatever it is, because something else about the picture changed. */
    fun forget() {
        drawn = null
    }
}

/**
 * The farthest any part of the picture can move from one pose to another, as a part of the pet's
 * size. Never too little: the picture reaches half its size to each side and 0.9 above its feet.
 */
internal fun farthestMove(
    from: Pose,
    to: Pose,
): Float {
    if (from.turned != to.turned) return 1f
    val leaned = abs(to.tilt - from.tilt) * (PI / 180).toFloat() * REACH
    return abs(to.up - from.up) + abs(to.tall - from.tall) + abs(to.wide - from.wide) / 2 + leaned
}

/** From the feet to the farthest corner, stretched as far as any motion stretches it. */
private const val REACH = 1.2f
