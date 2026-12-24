package app.petcompanion.overlay

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.View
import app.petcompanion.anim.PetAnimator
import app.petcompanion.anim.WalkingPet
import app.petcompanion.stage.PetStage
import app.petcompanion.stage.StagePoint
import app.petcompanion.stage.StageSize
import app.petcompanion.stage.Walker

/** The stage made of small windows: one the size of the pet, and one for the ball. */
class WindowStage(
    private val context: Context,
    private val animator: PetAnimator,
) : PetStage {
    private val windows = Windows(context)
    private val side = windows.px(PET_DP)
    private val params = Windows.params(side, side)
    private val walker = Walker(::moveTo) { (animator as? WalkingPet)?.stride(it) }
    private var ball: View? = null

    override var size: StageSize = measured()
        private set

    override var here: StagePoint = StagePoint(0, 0)
        private set

    /** Puts the pet's window up. Returns false if Android refused. */
    fun open(): Boolean = windows.add(animator.view, params)

    /** Takes every window down. */
    fun close() {
        walker.stop()
        showBall(null)
        windows.remove(animator.view)
    }

    /** Reads the screen size again after a turn. */
    fun measure() {
        walker.stop()
        size = measured()
    }

    override fun walkTo(
        point: StagePoint,
        millis: Long,
        arrived: () -> Unit,
    ) = walker.walk(here, size.inside(point), millis, arrived)

    override fun placeAt(point: StagePoint) {
        walker.stop()
        moveTo(size.inside(point))
    }

    override fun showBall(point: StagePoint?) {
        ball?.let(windows::remove)
        ball = null
        if (point == null) return
        val round = GradientDrawable()
        round.shape = GradientDrawable.OVAL
        round.setColor(BALL_COLOUR)
        val view = View(context)
        view.background = round
        val across = windows.px(BALL_DP)
        val place = Windows.params(across, across, touchable = false)
        place.x = point.x + side / 2
        place.y = point.y + side - across
        if (windows.add(view, place)) ball = view
    }

    override fun play(behaviour: String) = animator.play(behaviour)

    private fun moveTo(point: StagePoint) {
        if (point == here) return
        here = point
        params.x = point.x
        params.y = point.y
        windows.update(animator.view, params)
    }

    private fun measured(): StageSize {
        val space = windows.space()
        return StageSize(space.x, space.y, side)
    }

    private companion object {
        const val PET_DP = 96
        const val BALL_DP = 22
        const val BALL_COLOUR = 0xFFD9573B.toInt()
    }
}
