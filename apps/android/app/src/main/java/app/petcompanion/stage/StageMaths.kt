package app.petcompanion.stage

import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.roundToLong
import kotlin.random.Random

/** The top left corner of the pet, in pixels. */
data class StagePoint(
    val x: Int,
    val y: Int,
)

/** The space the pet can move in and its own size, in pixels. */
data class StageSize(
    val width: Int,
    val height: Int,
    val pet: Int,
) {
    private val spareX = (width - pet).coerceAtLeast(0)
    private val spareY = (height - pet).coerceAtLeast(0)

    /** Keeps the whole pet on the screen. */
    fun inside(point: StagePoint): StagePoint = StagePoint(point.x.coerceIn(0, spareX), point.y.coerceIn(0, spareY))

    /** A point given in thousandths of the screen, as the core stores the favourite spot. */
    fun fromThousandths(
        x: Int,
        y: Int,
    ): StagePoint = inside(StagePoint((spareX * x / 1_000f).roundToInt(), (spareY * y / 1_000f).roundToInt()))

    /** The same point in thousandths, from 0 to 1000, whatever the screen size. */
    fun toThousandths(point: StagePoint): StagePoint {
        val safe = inside(point)
        return StagePoint(thousandth(safe.x, spareX), thousandth(safe.y, spareY))
    }

    private fun thousandth(
        value: Int,
        spare: Int,
    ): Int = if (spare == 0) 0 else (value * 1_000f / spare).roundToInt().coerceIn(0, 1_000)
}

/** Turns the place the core named into a point on this screen. Unknown names mean "stay". */
fun pointFor(
    place: String,
    spot: StagePoint,
    here: StagePoint,
    size: StageSize,
    random: Random,
): StagePoint =
    when (place) {
        "home_spot" -> spot
        "bowl" -> size.fromThousandths(80, 920)
        "person" -> size.fromThousandths(500, 780)
        "roam" -> size.fromThousandths(random.nextInt(0, 1_001), random.nextInt(600, 1_001))
        "somewhere" -> size.fromThousandths(random.nextInt(0, 1_001), random.nextInt(50, 1_001))
        "edge" -> size.inside(StagePoint(if (here.x * 2 < size.width - size.pet) 0 else size.width, here.y))
        else -> size.inside(here)
    }

/** How long a walk takes: a steady pace, never a jump and never a long march. */
fun walkMillis(
    from: StagePoint,
    to: StagePoint,
    size: StageSize,
    hurried: Boolean,
): Long {
    val pets = hypot((to.x - from.x).toDouble(), (to.y - from.y).toDouble()) / size.pet.coerceAtLeast(1)
    val perPet = if (hurried) 160 else 420
    return (pets * perPet).roundToLong().coerceIn(0L, 4_000L)
}
