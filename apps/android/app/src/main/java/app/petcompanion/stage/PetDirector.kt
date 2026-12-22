package app.petcompanion.stage

import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetView
import kotlin.random.Random

/** Where the pet is drawn: windows over other apps, or the room inside this app. */
interface PetStage {
    /** The space there is now. */
    val size: StageSize

    /** Where the pet is now. */
    val here: StagePoint

    /** Walks the pet to [point] and then calls [arrived]. A new walk replaces this one, silently. */
    fun walkTo(
        point: StagePoint,
        millis: Long,
        arrived: () -> Unit,
    )

    /** Moves the pet at once and stops any walk. */
    fun placeAt(point: StagePoint)

    /** Shows the ball, or hides it when [point] is null. */
    fun showBall(point: StagePoint?)

    /** Plays a behaviour on the pet. */
    fun play(behaviour: String)
}

/** Plays out what the core decided: which way to walk, when the ball is reached. It decides nothing. */
class PetDirector(
    private val stage: PetStage,
    private val send: (PetEvent) -> Unit,
    private val random: Random = Random.Default,
) {
    private var ball: StagePoint? = null
    private var spot: StagePoint? = null
    private var held = false

    /** Shows one answer from the core. */
    fun show(view: PetView) {
        val size = stage.size
        val home = size.fromThousandths(view.spotX.toInt(), view.spotY.toInt())
        if (spot == null) stage.placeAt(home)
        spot = home
        stage.play(view.behaviour)
        val target = ball
        if (view.behaviour == CHASE && target != null) {
            walk(target, hurried = true) {
                clearBall()
                send(PetEvent.BallReached)
            }
            return
        }
        clearBall()
        if (held) return
        val place = if (view.behaviour == BRING) "person" else view.place
        walk(pointFor(place, home, stage.here, size, random), view.behaviour in HURRIED) { }
    }

    /** Throws the ball to the far side of the screen (F-17). */
    fun throwBall() {
        val size = stage.size
        val far = if (stage.here.x * 2 < size.width) random.nextInt(700, 1_001) else random.nextInt(0, 300)
        val landing = size.fromThousandths(far, random.nextInt(600, 950))
        ball = landing
        stage.showBall(landing)
        send(PetEvent.BallThrown)
    }

    /** Lifts the pet (F-10). */
    fun pickUp() {
        held = true
        stage.placeAt(stage.here)
        send(PetEvent.PickedUp)
    }

    /** Moves the lifted pet with the finger. */
    fun carry(
        dx: Int,
        dy: Int,
    ) {
        if (held) stage.placeAt(stage.size.inside(StagePoint(stage.here.x + dx, stage.here.y + dy)))
    }

    /** Lets go here. This becomes the favourite spot (F-06). */
    fun drop() {
        held = false
        sendDropAt(stage.here)
    }

    /** Lets go without moving the favourite spot, for when the pet is sent home. */
    fun dropAtHome() {
        held = false
        sendDropAt(spot ?: stage.here)
    }

    /** Puts the pet down at its own spot if it is being held. */
    fun letGo() {
        if (held) dropAtHome()
    }

    /** The screen changed shape: put the pet back at its spot. */
    fun screenChanged() {
        ball = null
        stage.showBall(null)
        spot = null
    }

    private fun sendDropAt(point: StagePoint) {
        val at = stage.size.toThousandths(point)
        send(PetEvent.Dropped(at.x.toUShort(), at.y.toUShort()))
    }

    private fun clearBall() {
        ball = null
        stage.showBall(null)
    }

    private fun walk(
        to: StagePoint,
        hurried: Boolean,
        arrived: () -> Unit,
    ) {
        stage.walkTo(to, walkMillis(stage.here, to, stage.size, hurried), arrived)
    }

    private companion object {
        const val CHASE = "chase_ball"
        const val BRING = "bring_ball"
        val HURRIED = setOf("zoomies", "whistle_dash", CHASE)
    }
}
