package app.petcompanion.anim

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin

/** How the placeholder is drawn at one instant. Lengths are parts of the pet's own size. */
data class Pose(
    val up: Float = 0f,
    val wide: Float = 1f,
    val tall: Float = 1f,
    val tilt: Float = 0f,
    val turned: Boolean = false,
)

/**
 * The placeholder's few gentle movements. Each one starts and ends at its resting pose and then
 * stops, so an idle pet draws nothing at all. None of them shows falling, shaking in fear or
 * collapsing (rule 7).
 */
enum class Motion(
    val millis: Long,
) {
    /** Sitting; one slow breath. */
    BREATHE(2_400),

    /** Curled up low; one slow breath. */
    SLEEP(3_200),

    /** Small happy bobs. */
    BOB(1_600),

    /** Bigger, bouncier bobs. */
    BOUNCE(1_600),

    /** Leans to one side and back. */
    TILT(1_400),

    /** Long and low, then back. */
    STRETCH(2_000),

    /** Turns all the way around on the spot. */
    TWIRL(1_400),

    /** Turned away from the person. A comic huff, nothing more (F-15). */
    TURN_AWAY(1_200),

    /** Lifted: a little sway. */
    HELD(1_800),

    /** Settles softly down. */
    SETTLE(900),
    ;

    /** The pose at [progress], from 0 to 1. */
    fun poseAt(progress: Float): Pose {
        val p = progress.coerceIn(0f, 1f)
        val swell = sin(p * PI).toFloat()
        val beat = abs(sin(p * 3 * PI)).toFloat()
        val sway = sin(p * 2 * PI).toFloat()
        return when (this) {
            BREATHE -> Pose(tall = 1f + 0.03f * swell)
            SLEEP -> Pose(wide = 1.06f, tall = 0.78f + 0.03f * swell)
            BOB -> Pose(up = 0.05f * beat)
            BOUNCE -> Pose(up = 0.12f * beat, tall = 1f + 0.04f * swell)
            TILT -> Pose(tilt = 14f * swell)
            STRETCH -> Pose(wide = 1f + 0.14f * swell, tall = 1f - 0.12f * swell)
            TWIRL -> Pose(up = 0.05f * swell, wide = 1f - 0.8f * abs(sway), turned = p in 0.25f..0.75f)
            TURN_AWAY -> Pose(tall = 1f + 0.05f * swell, turned = true)
            HELD -> Pose(up = 0.06f, tilt = 5f * sway)
            SETTLE -> Pose(tall = 1f - 0.08f * swell)
        }
    }
}

/** The motion for each behaviour name the core can send. The core picks the behaviour, never this file. */
fun motionFor(behaviour: String): Motion =
    when (behaviour) {
        "nap", "nap_in_favourite_spot", "sleep_curled", "odd_nap" -> Motion.SLEEP
        "wag", "ear_perk", "wander", "eat_happily", "bring_ball", "borrow_icon", "play_with_toy" -> Motion.BOB
        "happy_wiggle", "zoomies", "whistle_dash", "chase_ball" -> Motion.BOUNCE
        "head_tilt", "roll_over" -> Motion.TILT
        "stretch", "yawn", "morning_hello" -> Motion.STRETCH
        "happy_spin" -> Motion.TWIRL
        "comic_huff", "sulky_turn_away" -> Motion.TURN_AWAY
        "held_up" -> Motion.HELD
        "soft_landing", "shake_off" -> Motion.SETTLE
        else -> Motion.BREATHE
    }
