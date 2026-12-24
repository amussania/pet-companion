package app.petcompanion.anim

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View

/**
 * The stand-in pet until it has a body with moving parts: its painting, free-standing and whole,
 * or a plain shape while there is no painting. It turns to face the way it walks and bobs with each
 * step. It draws only while a motion or a walk is on.
 *
 * QC-NOTE: not shippable art (docs/adr/0004-cut-out-puppet-animation.md). A painting with a painted
 * background shows that background as a rectangle; only a transparent PNG stands free.
 */
@SuppressLint("ViewConstructor")
class SpritePetView(
    context: Context,
) : View(context),
    PetAnimator,
    WalkingPet {
    private val sprite = SpriteDrawing()
    private var art: Bitmap? = null
    private var motion = Motion.BREATHE
    private var pose = Motion.BREATHE.poseAt(0f)
    private var walking: Stride? = null
    private var facing = Facing.LEFT
    private val player =
        MotionPlayer {
            pose = motion.poseAt(it)
            invalidate()
        }

    override val view: View get() = this

    override fun play(behaviour: String) {
        motion = motionFor(behaviour)
        player.play(motion.millis)
    }

    override fun show(art: Bitmap?) {
        this.art = art
        invalidate()
    }

    override fun stride(stride: Stride?) {
        if (stride != null) facing = facingFor(stride.dx, facing)
        walking = stride
        invalidate()
    }

    override fun release() {
        player.stop()
        walking = null
        show(null)
    }

    override fun onDetachedFromWindow() {
        player.stop()
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        sprite.draw(canvas, this, art, motion, walking?.let(::stepPose) ?: pose, facing)
    }
}
