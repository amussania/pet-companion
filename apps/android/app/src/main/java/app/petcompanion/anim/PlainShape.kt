package app.petcompanion.anim

import android.graphics.Canvas
import android.graphics.Paint

/** The simple friendly shape shown while a pet has no painting yet. */
internal class PlainShape {
    private val coat = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COAT }
    private val dark = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = DARK }

    /** Draws it around ([x], [y]) as it looks during [motion]. */
    fun draw(
        canvas: Canvas,
        x: Float,
        y: Float,
        radius: Float,
        motion: Motion,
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
