package app.petcompanion.anim

import kotlin.math.PI
import kotlin.math.roundToInt
import kotlin.math.sin

/** One instant of a walk across the screen: how far sideways it goes in all, and how much is done. */
data class Stride(
    val dx: Int,
    val progress: Float,
    val millis: Long,
)

/**
 * An animator that can show the pet walking. The stage tells it about every frame of a walk, so
 * the steps have no clock of their own and cannot go on after the walk has ended.
 */
interface WalkingPet {
    /** The walk is at this point, or is over when [stride] is null. */
    fun stride(stride: Stride?)
}

/** Which side of the screen the pet looks towards. */
enum class Facing {
    LEFT,
    RIGHT,
}

/**
 * QC-NOTE: nothing says which way a painting looks. The one free-standing sprite there is looks
 * left, so left is assumed for all; a pet painted the other way would walk backwards.
 */
private val ART_FACES = Facing.LEFT

/** One step takes about this long. */
private const val STEP_MILLIS = 360f

/** The way to face for a walk of [dx] pixels. Straight up or down keeps the way it faces [now]. */
fun facingFor(
    dx: Int,
    now: Facing,
): Facing =
    when {
        dx < 0 -> Facing.LEFT
        dx > 0 -> Facing.RIGHT
        else -> now
    }

/** Whether the art is drawn as its mirror picture. */
fun mirrored(
    facing: Facing,
    turned: Boolean,
): Boolean = (facing != ART_FACES) != turned

/** Whole steps in a walk of [millis], so that it starts and ends standing. */
fun stepCount(millis: Long): Int = (millis / STEP_MILLIS).roundToInt().coerceAtLeast(1)

/** A small bob for every step: a little taller on the way up, a little wider on landing (rule 7). */
fun stepPose(stride: Stride): Pose {
    val steps = stride.progress.coerceIn(0f, 1f) * stepCount(stride.millis)
    val step = steps - steps.toInt()
    val lift = sin(step * PI).toFloat()
    val spring = sin(step * 2 * PI).toFloat()
    return Pose(up = 0.05f * lift, wide = 1f - 0.03f * spring, tall = 1f + 0.04f * spring)
}
