package app.petcompanion.anim.puppet

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import app.petcompanion.anim.Facing
import app.petcompanion.anim.MotionPlayer
import app.petcompanion.anim.PetAnimator
import app.petcompanion.anim.SpriteDrawing
import app.petcompanion.anim.Stride
import app.petcompanion.anim.WalkingPet
import app.petcompanion.anim.facingFor
import app.petcompanion.anim.motionFor
import app.petcompanion.anim.stepPose
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException

/**
 * The pet as a cut-out puppet: a few layers on the plain Android canvas, with no animation engine
 * (docs/adr/0004-cut-out-puppet-animation.md). It draws only while a motion or a walk is on. If a
 * layer cannot be read, the pet is drawn as the sprite instead.
 *
 * QC-NOTE: the layers belong to the body template, so this shows the same animal for every pet with
 * that body and not the pet's own painting. That is for trying the movements, not for users.
 */
@SuppressLint("ViewConstructor")
class PuppetPetView(
    context: Context,
    private val templateId: String,
    private val puppet: Puppet,
) : View(context),
    PetAnimator,
    WalkingPet {
    private val sprite = SpriteDrawing()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val drawn = Matrix()
    private val area = RectF()
    private var art: Bitmap? = null
    private var pictures: List<Bitmap> = emptyList()
    private var unreadable = false
    private var loading: Job? = null
    private val scope: CoroutineScope = MainScope()
    private var place = placePuppet(puppet, 0, 0)
    private var behaviour = ""
    private var progress = 0f
    private var walking: Stride? = null
    private var facing = Facing.LEFT
    private val player =
        MotionPlayer {
            progress = it
            // During a walk the steps are drawn instead, so the motion has nothing to show.
            if (walking == null) invalidate()
        }

    override val view: View get() = this

    override fun play(behaviour: String) {
        this.behaviour = behaviour
        player.play(puppetMotionFor(behaviour).millis)
    }

    /** Keeps the painting for the sprite, and reads the layers the first time. */
    override fun show(art: Bitmap?) {
        this.art = art
        invalidate()
        if (loading != null) return
        loading =
            scope.launch {
                val read = withContext(Dispatchers.IO) { readPictures() }
                unreadable = read == null
                pictures = read.orEmpty()
                invalidate()
            }
    }

    override fun stride(stride: Stride?) {
        if (stride != null) facing = facingFor(stride.dx, facing)
        walking = stride
        invalidate()
    }

    override fun release() {
        player.stop()
        scope.cancel()
        walking = null
        art = null
        pictures = emptyList()
        invalidate()
    }

    override fun onDetachedFromWindow() {
        player.stop()
        super.onDetachedFromWindow()
    }

    override fun onSizeChanged(
        w: Int,
        h: Int,
        oldw: Int,
        oldh: Int,
    ) {
        super.onSizeChanged(w, h, oldw, oldh)
        place = placePuppet(puppet, w, h)
    }

    override fun onDraw(canvas: Canvas) {
        if (unreadable) {
            val motion = motionFor(behaviour)
            sprite.draw(canvas, this, art, motion, walking?.let(::stepPose) ?: motion.poseAt(progress), facing)
            return
        }
        val pose = walking?.let(::puppetStep) ?: puppetMotionFor(behaviour).poseAt(progress)
        // Until the pictures are read there are none, and nothing is drawn.
        for ((layer, picture) in puppet.layers.zip(pictures)) {
            if (layer.part == Part.EYELIDS && !pose.eyesShut) continue
            drawn.setValues(layerMove(puppet, layer, pose, place, facing).matrixValues())
            area.set(layer.x.toFloat(), layer.y.toFloat(), (layer.x + layer.width).toFloat(), (layer.y + layer.height).toFloat())
            canvas.save()
            canvas.concat(drawn)
            canvas.drawBitmap(picture, null, area, paint)
            canvas.restore()
        }
    }

    private fun readPictures(): List<Bitmap>? {
        val read = puppet.layers.mapNotNull { readPicture("puppet/$templateId/${it.file}") }
        return read.takeIf { it.size == puppet.layers.size }
    }

    private fun readPicture(path: String): Bitmap? =
        try {
            context.assets.open(path).use { BitmapFactory.decodeStream(it) }
        } catch (_: IOException) {
            null
        }
}
