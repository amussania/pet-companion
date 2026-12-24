package app.petcompanion.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.widget.FrameLayout
import app.petcompanion.anim.PetAnimator
import app.petcompanion.anim.WalkingPet
import app.petcompanion.stage.PetStage
import app.petcompanion.stage.StagePoint
import app.petcompanion.stage.StageSize
import app.petcompanion.stage.Walker
import kotlinx.coroutines.flow.MutableStateFlow

/** The pet's room inside the app: the same stage as the overlay, drawn in one view. */
@SuppressLint("ViewConstructor")
class RoomStage(
    context: Context,
    val animator: PetAnimator,
) : FrameLayout(context),
    PetStage {
    private val density = resources.displayMetrics.density
    private val side = (PET_DP * density).toInt()
    private val ball = View(context)
    private val walker = Walker(::moveTo) { (animator as? WalkingPet)?.stride(it) }

    /** Turns true once the room has a size and the pet can be placed in it. */
    val ready = MutableStateFlow(false)

    override val size: StageSize get() = StageSize(width, height, side)

    override var here: StagePoint = StagePoint(0, 0)
        private set

    init {
        val round = GradientDrawable()
        round.shape = GradientDrawable.OVAL
        round.setColor(BALL_COLOUR)
        ball.background = round
        ball.visibility = View.GONE
        val across = (BALL_DP * density).toInt()
        addView(ball, LayoutParams(across, across))
        addView(animator.view, LayoutParams(side, side))
    }

    override fun onSizeChanged(
        w: Int,
        h: Int,
        oldw: Int,
        oldh: Int,
    ) {
        super.onSizeChanged(w, h, oldw, oldh)
        ready.value = w > 0 && h > 0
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
        ball.visibility = if (point == null) View.GONE else View.VISIBLE
        if (point != null) {
            ball.translationX = point.x + side / 2f
            ball.translationY = point.y + side - BALL_DP * density
        }
    }

    override fun play(behaviour: String) = animator.play(behaviour)

    /** Stops everything when the room closes. */
    fun release() {
        walker.stop()
        animator.release()
    }

    private fun moveTo(point: StagePoint) {
        here = point
        animator.view.translationX = point.x.toFloat()
        animator.view.translationY = point.y.toFloat()
    }

    private companion object {
        const val PET_DP = 128
        const val BALL_DP = 24
        const val BALL_COLOUR = 0xFFD9573B.toInt()
    }
}
