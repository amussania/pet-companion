package app.petcompanion.anim

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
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
    private val shape = PlainShape()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val drawn = Matrix()
    private val place = RectF()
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
        val now = walking?.let(::stepPose) ?: pose
        val picture = art
        val box = spriteBox(width, height, picture?.width ?: 1, picture?.height ?: 1)
        val move = poseMove(now, box.footX, box.bottom, box.unit, mirrored(facing, now.turned))
        drawn.setValues(move.matrixValues())
        canvas.save()
        canvas.concat(drawn)
        if (picture == null) {
            val radius = box.unit * GROUND
            shape.draw(canvas, box.footX, box.bottom - radius, radius, motion)
        } else {
            place.set(box.left, box.top, box.right, box.bottom)
            canvas.drawBitmap(picture, null, place, paint)
        }
        canvas.restore()
    }
}
