package app.petcompanion.anim

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

/** A point in a view, in pixels. */
data class Spot(
    val x: Float,
    val y: Float,
)

/**
 * A flat move: x' = a*x + c*y + tx and y' = b*x + d*y + ty. Plain numbers, so the tests check
 * the very same sums the canvas is given.
 */
data class Move(
    val a: Float = 1f,
    val b: Float = 0f,
    val c: Float = 0f,
    val d: Float = 1f,
    val tx: Float = 0f,
    val ty: Float = 0f,
) {
    /** Where a point ends up. */
    fun map(
        x: Float,
        y: Float,
    ): Spot = Spot(a * x + c * y + tx, b * x + d * y + ty)

    /** The nine numbers in the order android.graphics.Matrix takes them. */
    fun matrixValues(): FloatArray = floatArrayOf(a, c, tx, b, d, ty, 0f, 0f, 1f)
}

/** This move first, and [next] after it. */
fun Move.then(next: Move): Move =
    Move(
        a = next.a * a + next.c * b,
        b = next.b * a + next.d * b,
        c = next.a * c + next.c * d,
        d = next.b * c + next.d * d,
        tx = next.a * tx + next.c * ty + next.tx,
        ty = next.b * tx + next.d * ty + next.ty,
    )

/** Stretches by [wide] and [tall] and leans by [degrees], all about one fixed point. */
fun moveAbout(
    x: Float,
    y: Float,
    wide: Float,
    tall: Float,
    degrees: Float,
): Move {
    val turn = degrees * PI / 180
    val a = cos(turn).toFloat() * wide
    val b = sin(turn).toFloat() * wide
    val c = -sin(turn).toFloat() * tall
    val d = cos(turn).toFloat() * tall
    return Move(a, b, c, d, tx = x - a * x - c * y, ty = y - b * x - d * y)
}

/** Where the resting picture is drawn. [unit] is the pet's own size, which poses are measured in. */
data class SpriteBox(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float,
    val unit: Float,
) {
    /** How wide it is. */
    val width: Float get() = right - left

    /** How tall it is. */
    val height: Float get() = bottom - top

    /** The middle of the feet, across. */
    val footX: Float get() = (left + right) / 2

    /** The four corners. */
    fun corners(): List<Spot> = listOf(Spot(left, top), Spot(right, top), Spot(left, bottom), Spot(right, bottom))
}

/**
 * The biggest place for a picture, keeping its shape, where no motion can push a corner of it out
 * of the view: there is no frame, so anything cut off would show. The feet stand on one ground line.
 */
fun spriteBox(
    viewWidth: Int,
    viewHeight: Int,
    artWidth: Int,
    artHeight: Int,
): SpriteBox {
    val unit = min(viewWidth, viewHeight).toFloat()
    val footX = viewWidth / 2f
    val ground = viewHeight / 2f + unit * GROUND
    if (unit <= 0f || artWidth <= 0 || artHeight <= 0) return SpriteBox(footX, ground, footX, ground, unit)
    val lean = MOST_LEAN * PI / 180
    // Leaning about the feet moves the top sideways and one foot corner down.
    val sideways = artWidth / 2f * cos(lean).toFloat() + artHeight * sin(lean).toFloat()
    val dip = artWidth / 2f * sin(lean).toFloat()
    val scale =
        minOf(
            0.5f / sideways,
            (0.5f - GROUND) / dip,
            (0.5f + GROUND - MOST_UP) / (artHeight * MOST_TALL),
            1f / (artWidth * MOST_WIDE),
        ) * unit * 0.99f
    return SpriteBox(footX - artWidth * scale / 2, ground - artHeight * scale, footX + artWidth * scale / 2, ground, unit)
}

/** The move that turns the resting picture into [pose]: stretch and lean about the feet, then lift. */
fun poseMove(
    pose: Pose,
    footX: Float,
    ground: Float,
    unit: Float,
    mirror: Boolean,
): Move {
    val still = moveAbout(footX, ground, if (mirror) -pose.wide else pose.wide, pose.tall, pose.tilt)
    return still.copy(ty = still.ty - pose.up * unit)
}

/** The ground line, below the middle of the view, as a part of the pet's size. */
const val GROUND = 0.4f

// The furthest any motion goes. SpriteBoxTest fails if a motion goes further.
private const val MOST_LEAN = 14f
private const val MOST_UP = 0.12f
private const val MOST_TALL = 1.05f
private const val MOST_WIDE = 1.14f
