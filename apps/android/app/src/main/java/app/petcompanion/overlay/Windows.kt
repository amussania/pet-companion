package app.petcompanion.overlay

import android.content.Context
import android.graphics.PixelFormat
import android.graphics.Point
import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.view.WindowManager.LayoutParams

/** Adds and removes this app's windows over other apps. Nothing else in the app touches [WindowManager]. */
class Windows(
    private val context: Context,
) {
    private val manager = context.getSystemService(WindowManager::class.java)

    /** The room there is, without the system bars. */
    fun space(): Point {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val metrics = manager.currentWindowMetrics
            val bars = metrics.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars())
            return Point(metrics.bounds.width() - bars.left - bars.right, metrics.bounds.height() - bars.top - bars.bottom)
        }
        val screen = context.resources.displayMetrics
        return Point(screen.widthPixels, screen.heightPixels)
    }

    /** Pixels for a length in dp. */
    fun px(dp: Int): Int = (dp * context.resources.displayMetrics.density).toInt()

    /** Adds [view]. Returns false if Android refused. */
    fun add(
        view: View,
        params: LayoutParams,
    ): Boolean =
        try {
            manager.addView(view, params)
            true
        } catch (_: WindowManager.BadTokenException) {
            false
        } catch (_: SecurityException) {
            false
        }

    /**
     * Moves a window, if it is still there. A window just added counts, although Android only
     * attaches its view on the next frame.
     */
    fun update(
        view: View,
        params: LayoutParams,
    ) {
        try {
            manager.updateViewLayout(view, params)
        } catch (_: IllegalArgumentException) {
            // Not added yet, or already gone. The new place is kept in params.
        }
    }

    /** Takes a window away. */
    fun remove(view: View) {
        try {
            manager.removeViewImmediate(view)
        } catch (_: IllegalArgumentException) {
            // It was already gone.
        }
    }

    companion object {
        /**
         * A small window that never takes the keyboard and lets every touch outside it through. A
         * window that is not [touchable] is drawn a little see-through: Android 12 and later
         * block touches to the app below a solid one.
         */
        fun params(
            width: Int,
            height: Int,
            touchable: Boolean = true,
        ): LayoutParams {
            var flags = LayoutParams.FLAG_NOT_FOCUSABLE or LayoutParams.FLAG_NOT_TOUCH_MODAL
            if (!touchable) flags = flags or LayoutParams.FLAG_NOT_TOUCHABLE
            val params = LayoutParams(width, height, LayoutParams.TYPE_APPLICATION_OVERLAY, flags, PixelFormat.TRANSLUCENT)
            params.gravity = Gravity.TOP or Gravity.LEFT
            if (!touchable) params.alpha = 0.7f
            return params
        }
    }
}
