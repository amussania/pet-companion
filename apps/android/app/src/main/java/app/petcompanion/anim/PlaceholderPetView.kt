package app.petcompanion.anim

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader
import android.view.View
import kotlin.math.max
import kotlin.math.min

/**
 * The stand-in pet until the artist's Rive bodies exist: the painting in a soft round frame, or
 * a simple friendly shape, with a gentle bob. It draws only while a motion plays.
 */
@SuppressLint("ViewConstructor")
class PlaceholderPetView(
    context: Context,
) : View(context),
    PetAnimator {
    private val coat = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COAT }
    private val dark = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = DARK }
    private val painting = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private var art: Bitmap? = null
    private var motion = Motion.BREATHE
    private var pose = Motion.BREATHE.poseAt(0f)
    private var running: ValueAnimator? = null

    override val view: View get() = this

    override fun play(behaviour: String) {
        running?.cancel()
        motion = motionFor(behaviour)
        pose = motion.poseAt(0f)
        invalidate()
        // Someone who turned animations off sees a still pet in the right pose.
        if (!ValueAnimator.areAnimatorsEnabled()) return
        val animator = ValueAnimator.ofFloat(0f, 1f)
        animator.duration = motion.millis
        animator.addUpdateListener {
            pose = motion.poseAt(it.animatedValue as Float)
            invalidate()
        }
        animator.start()
        running = animator
    }

    override fun show(art: Bitmap?) {
        this.art = art
        painting.shader = art?.let { BitmapShader(it, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP) }
        invalidate()
    }

    override fun release() {
        running?.cancel()
        running = null
        show(null)
    }

    override fun onDetachedFromWindow() {
        running?.cancel()
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        val size = min(width, height).toFloat()
        val radius = size * 0.4f
        val x = width / 2f
        val ground = height / 2f + radius
        canvas.save()
        canvas.translate(0f, -pose.up * size)
        canvas.rotate(pose.tilt, x, ground)
        canvas.scale(if (pose.turned) -pose.wide else pose.wide, pose.tall, x, ground)
        val picture = art
        if (picture == null) {
            drawShape(canvas, x, ground - radius, radius)
        } else {
            drawPainting(canvas, picture, x, ground - radius, radius)
        }
        canvas.restore()
    }

    private fun drawPainting(
        canvas: Canvas,
        picture: Bitmap,
        x: Float,
        y: Float,
        radius: Float,
    ) {
        val scale = max(radius * 2 / picture.width, radius * 2 / picture.height)
        val place = Matrix()
        place.setScale(scale, scale)
        place.postTranslate(x - picture.width * scale / 2, y - picture.height * scale / 2)
        painting.shader?.setLocalMatrix(place)
        canvas.drawCircle(x, y, radius, painting)
    }

    private fun drawShape(
        canvas: Canvas,
        x: Float,
        y: Float,
        radius: Float,
    ) {
        canvas.drawCircle(x - radius * 0.7f, y - radius * 0.6f, radius * 0.38f, dark)
        canvas.drawCircle(x + radius * 0.7f, y - radius * 0.6f, radius * 0.38f, dark)
        canvas.drawCircle(x, y, radius * 0.9f, coat)
        // From behind there is no face: that is all the huff is.
        if (motion == Motion.TURN_AWAY) return
        if (motion == Motion.SLEEP) {
            canvas.drawRect(x - radius * 0.5f, y - radius * 0.1f, x - radius * 0.2f, y - radius * 0.04f, dark)
            canvas.drawRect(x + radius * 0.2f, y - radius * 0.1f, x + radius * 0.5f, y - radius * 0.04f, dark)
        } else {
            canvas.drawCircle(x - radius * 0.35f, y - radius * 0.1f, radius * 0.1f, dark)
            canvas.drawCircle(x + radius * 0.35f, y - radius * 0.1f, radius * 0.1f, dark)
        }
        canvas.drawCircle(x, y + radius * 0.2f, radius * 0.14f, dark)
    }

    private companion object {
        const val COAT = 0xFFE3B07C.toInt()
        const val DARK = 0xFF5C3A25.toInt()
    }
}
