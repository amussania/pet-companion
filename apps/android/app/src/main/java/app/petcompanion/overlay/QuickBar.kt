package app.petcompanion.overlay

import android.content.Context
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.annotation.StringRes
import app.petcompanion.R
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetEvent
import app.petcompanion.core.treats
import app.petcompanion.pet.Copy
import app.petcompanion.pet.fillIn
import app.petcompanion.stage.StagePoint
import app.petcompanion.stage.StageSize

private fun softBackground(radius: Float): GradientDrawable {
    val back = GradientDrawable()
    back.setColor(0xFFFFF8EF.toInt())
    back.cornerRadius = radius
    return back
}

/** The few things to do with the pet: treats, the ball, its name, and sending it home. */
class QuickBar(
    private val context: Context,
    private val card: PetCard,
    private val tell: (PetEvent) -> Unit,
    private val throwBall: () -> Unit,
    private val sendHome: () -> Unit,
) {
    private val windows = Windows(context)
    private var bar: View? = null
    private val hideSoon = Runnable { hide() }

    /** Shows the bar beside the pet for a few seconds. It never covers the pet. */
    fun showNear(
        pet: StagePoint,
        size: StageSize,
    ) {
        val shown = bar
        if (shown != null) {
            stayAWhile(shown)
            return
        }
        val view = build()
        view.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        val params = Windows.params(WRAP_CONTENT, WRAP_CONTENT)
        val onLeft = pet.x * 2 > size.width - size.pet
        params.x = if (onLeft) pet.x - view.measuredWidth else pet.x + size.pet
        params.y = pet.y.coerceIn(0, (size.height - view.measuredHeight).coerceAtLeast(0))
        if (windows.add(view, params)) {
            bar = view
            stayAWhile(view)
        }
    }

    /** Takes the bar away. */
    fun hide() {
        val shown = bar ?: return
        shown.removeCallbacks(hideSoon)
        bar = null
        windows.remove(shown)
    }

    private fun stayAWhile(view: View) {
        view.removeCallbacks(hideSoon)
        view.postDelayed(hideSoon, STAY_MILLIS)
    }

    private fun build(): View {
        val column = LinearLayout(context)
        column.orientation = LinearLayout.VERTICAL
        column.background = softBackground(windows.px(16).toFloat())
        // Treats are there only if the person has feeding on (F-13).
        for (treat in if (card.feeding) treats() else emptyList()) {
            column.addView(button(Copy.text(context, "treat.$treat", card.name)) { tell(PetEvent.Fed) })
        }
        column.addView(button(line(R.string.app_room_ball), throwBall))
        column.addView(button(line(R.string.app_room_call)) { tell(PetEvent.CalledByName) })
        column.addView(button(line(R.string.notification_overlay_hide), sendHome))
        return column
    }

    private fun line(
        @StringRes id: Int,
    ): String = fillIn(context.getString(id), card.name)

    private fun button(
        text: String,
        action: () -> Unit,
    ): Button {
        val button = Button(context, null, android.R.attr.borderlessButtonStyle)
        button.text = text
        button.isAllCaps = false
        button.setTextColor(TEXT_COLOUR)
        button.setOnClickListener {
            hide()
            action()
        }
        return button
    }

    private companion object {
        const val STAY_MILLIS = 6_000L
        const val TEXT_COLOUR = 0xFF4A2F1E.toInt()
    }
}

/** A short label at the bottom of the screen that lets touches through. */
class OverlaySign(
    private val context: Context,
    @StringRes private val text: Int,
) {
    private val windows = Windows(context)
    private var sign: View? = null
    private var where: Rect? = null

    /** Shows the label. */
    fun show() {
        if (sign != null) return
        val label = TextView(context)
        val pad = windows.px(20)
        label.setText(text)
        label.setTextColor(0xFF4A2F1E.toInt())
        label.setPadding(pad, pad, pad, pad)
        label.background = softBackground(windows.px(28).toFloat())
        label.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        val space = windows.space()
        val params = Windows.params(WRAP_CONTENT, WRAP_CONTENT, touchable = false)
        params.x = (space.x - label.measuredWidth) / 2
        params.y = space.y - label.measuredHeight - pad
        if (windows.add(label, params)) {
            sign = label
            where = Rect(params.x - pad, params.y - pad, params.x + label.measuredWidth + pad, space.y)
        }
    }

    /** Hides the label. */
    fun hide() {
        sign?.let(windows::remove)
        sign = null
        where = null
    }

    /** Where the label is, with a little room around it, or null while hidden. */
    fun area(): Rect? = where
}
