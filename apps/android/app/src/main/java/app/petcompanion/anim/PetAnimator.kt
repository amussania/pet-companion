package app.petcompanion.anim

import android.graphics.Bitmap
import android.view.View

/**
 * Everything the app knows about drawing a pet. Whatever draws it implements this, and nothing
 * outside this package changes (docs/adr/0003 and docs/adr/0004).
 */
interface PetAnimator {
    /** The view that draws the pet. */
    val view: View

    /** Plays the state named by the core's behaviour, then rests in it without drawing. */
    fun play(behaviour: String)

    /** Shows the pet's painting, or the built-in shape when [art] is null. */
    fun show(art: Bitmap?)

    /** Stops drawing and lets go of the painting. */
    fun release()
}

/** Where an artist's file for a body template lives in the app's assets. */
fun rivAsset(templateId: String): String = "art/$templateId.riv"

/**
 * Picks an animator for a body. The order is: the artist's Rive file, then a cut-out
 * puppet, then the placeholder, which shows the painting free-standing or a plain shape.
 *
 * QC-NOTE: [rive] is null everywhere today. No Rive runtime is in the app and no .riv file
 * exists yet (ADR 0003).
 */
class PetAnimators(
    private val hasAsset: (String) -> Boolean,
    private val placeholder: () -> PetAnimator,
    private val rive: ((String) -> PetAnimator?)? = null,
    private val puppet: (String) -> PetAnimator? = { null },
) {
    /** An animator for [templateId]. Always returns one. */
    fun animatorFor(templateId: String): PetAnimator {
        val file = rivAsset(templateId)
        val drawn = if (rive != null && hasAsset(file)) rive.invoke(file) else null
        return drawn ?: puppet(templateId) ?: placeholder()
    }
}
