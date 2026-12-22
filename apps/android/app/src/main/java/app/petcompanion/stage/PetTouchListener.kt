package app.petcompanion.stage

import android.annotation.SuppressLint
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration

/** Feeds a view's touches to [TouchClassifier] and passes on what they meant. */
class PetTouchListener(
    private val view: View,
    private val onTouch: (Touch) -> Unit,
) : View.OnTouchListener {
    private val slop = ViewConfiguration.get(view.context).scaledTouchSlop.toFloat()
    private val fingers = TouchClassifier(slop, slop * STROKE_SLOPS)
    private val hold = Runnable { fingers.heldLongEnough()?.let(onTouch) }

    // The view is described for screen readers and has click actions of its own.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouch(
        touched: View,
        event: MotionEvent,
    ): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                fingers.down(event.rawX, event.rawY)
                view.postDelayed(hold, ViewConfiguration.getLongPressTimeout().toLong())
            }

            MotionEvent.ACTION_MOVE -> {
                fingers.move(event.rawX, event.rawY)?.let(onTouch)
            }

            MotionEvent.ACTION_UP -> {
                view.removeCallbacks(hold)
                fingers.up()?.let(onTouch)
            }

            MotionEvent.ACTION_CANCEL -> {
                view.removeCallbacks(hold)
                fingers.up(cancelled = true)?.let(onTouch)
            }
        }
        return true
    }

    private companion object {
        const val STROKE_SLOPS = 6
    }
}
