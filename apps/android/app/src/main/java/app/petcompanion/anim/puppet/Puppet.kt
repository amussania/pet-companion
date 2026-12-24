package app.petcompanion.anim.puppet

import app.petcompanion.anim.Facing
import app.petcompanion.anim.GROUND
import app.petcompanion.anim.Move
import app.petcompanion.anim.Spot
import app.petcompanion.anim.moveAbout
import app.petcompanion.anim.poseMove
import app.petcompanion.anim.then
import kotlin.math.min

/** One picture of a puppet: where it sits on the whole drawing, and the point it turns about, in pixels. */
data class Layer(
    val part: Part,
    val file: String,
    val x: Int,
    val y: Int,
    val width: Int,
    val height: Int,
    val pivotX: Int,
    val pivotY: Int,
    val z: Int,
) {
    /** The four corners on the whole drawing. */
    fun corners(): List<Spot> {
        val left = x.toFloat()
        val top = y.toFloat()
        return listOf(Spot(left, top), Spot(left + width, top), Spot(left, top + height), Spot(left + width, top + height))
    }
}

/** A body cut into layers, from back to front. Its feet stand on the bottom edge, in the middle. */
data class Puppet(
    val faces: Facing,
    val width: Int,
    val height: Int,
    val layers: List<Layer>,
) {
    /** The head's own pivot, which the eyelids share. */
    val headLayer: Layer = layers.first { it.part == Part.HEAD }

    private val legs = layers.filter { it.part == Part.LEGS }

    /** Every second pair of legs swings the other way. */
    fun legSide(layer: Layer): Float = if (legs.indexOf(layer) % 2 == 0) 1f else -1f
}

/** Where the puppet stands in a view, and how much its drawing is scaled. */
data class PuppetPlace(
    val footX: Float,
    val ground: Float,
    val unit: Float,
    val scale: Float,
)

/**
 * The biggest place where no pose pushes a corner of any layer out of the view. Worked out from the
 * layers themselves, so it holds for every manifest. It goes through every pose: call it when the
 * view's size changes, not on every frame.
 */
fun placePuppet(
    puppet: Puppet,
    viewWidth: Int,
    viewHeight: Int,
): PuppetPlace {
    val unit = min(viewWidth, viewHeight).toFloat()
    val footX = viewWidth / 2f
    val ground = viewHeight / 2f + unit * GROUND
    if (unit <= 0f) return PuppetPlace(footX, ground, 0f, 0f)
    // About the feet, at the drawing's own size: how far each corner reaches grows in step with the scale.
    val drawn = PuppetPlace(footX = 0f, ground = 0f, unit = 0f, scale = 1f)
    var scale = unit / puppet.height
    for (pose in everyPuppetPose()) {
        val above = (0.5f + GROUND - pose.whole.up) * unit
        val below = (0.5f - GROUND + pose.whole.up) * unit
        for (layer in puppet.layers) {
            val move = layerMove(puppet, layer, pose, drawn, puppet.faces)
            for (corner in layer.corners()) {
                val at = move.map(corner.x, corner.y)
                scale = min(scale, room(at.x, unit / 2, unit / 2))
                scale = min(scale, room(at.y, above, below))
            }
        }
    }
    return PuppetPlace(footX, ground, unit, scale * SPARE)
}

/** The scale at which something [reach] away from the feet just fits. */
private fun room(
    reach: Float,
    before: Float,
    after: Float,
): Float =
    when {
        reach < 0f -> before / -reach
        reach > 0f -> after / reach
        else -> Float.MAX_VALUE
    }

/** The move from the whole drawing's pixels to the view's for one layer. */
fun layerMove(
    puppet: Puppet,
    layer: Layer,
    pose: PuppetPose,
    place: PuppetPlace,
    facing: Facing,
): Move {
    // Turns are given for a pet that faces left; on one drawn facing right they are the other way round.
    val side = if (puppet.faces == Facing.LEFT) 1f else -1f
    val withHead = layer.part == Part.HEAD || layer.part == Part.EYELIDS
    val hinge = if (withHead) puppet.headLayer else layer
    val swing = if (layer.part == Part.LEGS) puppet.legSide(layer) else 1f
    val turn = pose.turnOf(layer.part) * side * swing
    val own = moveAbout(hinge.pivotX.toFloat(), hinge.pivotY.toFloat(), 1f, 1f, turn)
    val low = if (withHead) pose.headLow * puppet.height else 0f
    val onView =
        Move(
            a = place.scale,
            d = place.scale,
            tx = place.footX - puppet.width / 2f * place.scale,
            ty = place.ground - puppet.height * place.scale,
        )
    val mirror = (facing != puppet.faces) != pose.whole.turned
    val whole = pose.whole.copy(tilt = pose.whole.tilt * side)
    return own
        .copy(ty = own.ty + low)
        .then(onView)
        .then(poseMove(whole, place.footX, place.ground, place.unit, mirror))
}

// Poses are sampled, so a hair's breadth is kept free for what lies between two samples.
private const val SPARE = 0.98f
