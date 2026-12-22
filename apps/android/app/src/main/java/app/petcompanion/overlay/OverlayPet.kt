package app.petcompanion.overlay

import android.content.Context
import android.graphics.Rect
import android.view.View
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.anim.PetAnimator
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetEvent
import app.petcompanion.pet.Copy
import app.petcompanion.stage.PetDirector
import app.petcompanion.stage.PetTouchListener
import app.petcompanion.stage.Touch
import app.petcompanion.ui.loadArt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** The pet over other apps: its windows, its touches and what the core says to show. */
class OverlayPet(
    private val context: Context,
    private val graph: AppGraph,
    private val scope: CoroutineScope,
    private val onSendHome: () -> Unit,
) {
    private var stage: WindowStage? = null
    private var director: PetDirector? = null
    private var animator: PetAnimator? = null
    private var bar: QuickBar? = null
    private var homeTarget: HomeTarget? = null
    private var showing: Job? = null

    /** Adds the windows. Returns false if Android refused, for example when the permission was taken back. */
    fun show(): Boolean {
        if (stage != null) return true
        val card = graph.pets.card.value ?: return false
        val drawn = graph.animators(context).animatorFor(card.templateId)
        val windows = WindowStage(context, drawn)
        // Start at the spot the core last named, and stay unseen until there is something to show.
        graph.pets.shown.value?.let { windows.placeAt(windows.size.fromThousandths(it.view.spotX.toInt(), it.view.spotY.toInt())) }
        drawn.view.visibility = View.INVISIBLE
        if (!windows.open()) {
            drawn.release()
            return false
        }
        val directs = PetDirector(windows, ::tell)
        animator = drawn
        stage = windows
        director = directs
        bar = QuickBar(context, card, ::tell, directs::throwBall, onSendHome)
        homeTarget = HomeTarget(context)
        prepareView(drawn.view, card)
        showing = scope.launch { follow(card, drawn, directs) }
        return true
    }

    private suspend fun follow(
        card: PetCard,
        drawn: PetAnimator,
        directs: PetDirector,
    ) {
        drawn.show(loadArt(card.artPath))
        graph.pets.shown.collect { latest ->
            if (latest != null) {
                drawn.view.visibility = if (latest.view.visible) View.VISIBLE else View.GONE
                drawn.view.contentDescription = Copy.text(context, latest.view.textKey, card.name)
                graph.touchFeel.play(latest)
                directs.show(latest.view)
            }
        }
    }

    private fun prepareView(
        view: View,
        card: PetCard,
    ) {
        view.contentDescription = card.name
        // For screen readers and switches, which click instead of touching.
        view.setOnClickListener { touched(Touch.Tap) }
        view.setOnTouchListener(PetTouchListener(view, ::touched))
    }

    private fun touched(touch: Touch) {
        val directs = director ?: return
        val windows = stage ?: return
        when (touch) {
            Touch.Tap -> {
                tell(PetEvent.Tap)
                bar?.showNear(windows.here, windows.size)
            }

            Touch.Stroke -> {
                tell(PetEvent.Petted)
            }

            Touch.PickUp -> {
                bar?.hide()
                homeTarget?.show()
                directs.pickUp()
            }

            is Touch.Carry -> {
                directs.carry(touch.dx.roundToInt(), touch.dy.roundToInt())
            }

            Touch.Drop -> {
                letGo(directs, windows)
            }
        }
    }

    /** Dropped on the little sign at the bottom, the pet goes home. Anywhere else is its new spot. */
    private fun letGo(
        directs: PetDirector,
        windows: WindowStage,
    ) {
        val middle = windows.here.x + windows.size.pet / 2
        val low = windows.here.y + windows.size.pet / 2
        val home = homeTarget?.contains(middle, low) == true
        homeTarget?.hide()
        if (home) {
            directs.dropAtHome()
            onSendHome()
        } else {
            directs.drop()
        }
    }

    /** On the app's own scope: a drop on the "send home" sign must arrive although this stops. */
    private fun tell(event: PetEvent) {
        graph.scope.launch { graph.pets.send(event) }
    }

    /** The phone was turned or resized. */
    fun screenChanged() {
        bar?.hide()
        homeTarget?.hide()
        stage?.measure()
        director?.screenChanged()
        tell(PetEvent.Tick)
    }

    /** Takes every window away but stays ready. */
    fun hide() {
        // The screen went off, or the app was opened, with the pet still in the hand.
        director?.letGo()
        showing?.cancel()
        showing = null
        bar?.hide()
        homeTarget?.hide()
        stage?.close()
        animator?.release()
        bar = null
        homeTarget = null
        stage = null
        director = null
        animator = null
    }

    /** Takes every window away for good. */
    fun release() = hide()
}

/** The sign that sends the pet home when it is dropped there. One gesture, always the same place. */
class HomeTarget(
    context: Context,
) {
    private val sign = OverlaySign(context, R.string.app_overlay_rest_here)

    /** Shows the sign while the pet is held. */
    fun show() = sign.show()

    /** Hides the sign. */
    fun hide() = sign.hide()

    /** Whether a point on the screen is on the sign. */
    fun contains(
        x: Int,
        y: Int,
    ): Boolean {
        val area: Rect = sign.area() ?: return false
        return area.contains(x, y)
    }
}
