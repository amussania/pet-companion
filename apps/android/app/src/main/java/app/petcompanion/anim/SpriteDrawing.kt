package app.petcompanion.anim

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.view.View

/** Draws a pet's painting free-standing and whole, or the plain shape while there is no painting. */
internal class SpriteDrawing {
    private val shape = PlainShape()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val drawn = Matrix()
    private val place = RectF()

    /** Draws [picture] in the middle of [view] in this [pose]. */
    fun draw(
        canvas: Canvas,
        view: View,
        picture: Bitmap?,
        motion: Motion,
        pose: Pose,
        facing: Facing,
    ) {
        val box = spriteBox(view.width, view.height, picture?.width ?: 1, picture?.height ?: 1)
        val move = poseMove(pose, box.footX, box.bottom, box.unit, mirrored(facing, pose.turned))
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
