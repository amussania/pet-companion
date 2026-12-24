package app.petcompanion.anim.puppet

import app.petcompanion.anim.Pose
import app.petcompanion.anim.Stride
import app.petcompanion.anim.stepCount
import app.petcompanion.anim.stepPose
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin

/** The parts a puppet can be cut into. [code] is the name used in its manifest. */
enum class Part(
    val code: String,
) {
    BODY("body"),
    TAIL("tail"),
    HEAD("head"),
    LEGS("legs"),
    EYELIDS("eyelids"),
}

/**
 * How a puppet is drawn at one instant. Plain numbers, so every pose can be checked against rule 7.
 * Turns are in degrees, clockwise for a pet drawn facing left. [whole] moves everything about the feet.
 */
data class PuppetPose(
    val whole: Pose = Pose(),
    val head: Float = 0f,
    val headLow: Float = 0f,
    val tail: Float = 0f,
    val legs: Float = 0f,
    val eyesShut: Boolean = false,
) {
    /** How far a part turns about its own pivot. Eyelids go with the head, and the body never turns alone. */
    fun turnOf(part: Part): Float =
        when (part) {
            Part.BODY -> 0f
            Part.TAIL -> tail
            Part.HEAD, Part.EYELIDS -> head
            Part.LEGS -> legs
        }
}

/**
 * The puppet's gentle movements. Each starts and ends in the same pose and then stops, so an idle
 * puppet draws nothing. None shows falling, shaking in fear or collapsing (rule 7).
 */
enum class PuppetMotion(
    val millis: Long,
) {
    /** One slow breath about the feet, and one blink. */
    BREATHE(2_400),

    /** Sitting idle: a slight sway, a breath and a blink. */
    SWAY(3_600),

    /** Low and tucked in with its eyes shut; one slow breath. */
    NAP(3_200),

    /** The tail goes from side to side. */
    TAIL_WAG(1_600),

    /** Small happy hops. */
    HOP(1_600),

    /** The head leans to one side and back. */
    HEAD_TILT(1_400),

    /** Long and low with a blissful squint, then back. */
    STRETCH(2_000),

    /** Turns all the way around on the spot. */
    SPIN(1_400),

    /** Turned away from the person. A comic huff, nothing more (F-15). */
    TURN_AWAY(1_200),

    /** Lifted: a little sway. */
    HELD(1_800),

    /** Settles softly down. */
    SETTLE(900),
    ;

    /** The pose at [progress], from 0 to 1. */
    fun poseAt(progress: Float): PuppetPose {
        val p = progress.coerceIn(0f, 1f)
        val swell = sin(p * PI).toFloat()
        val beat = abs(sin(p * 3 * PI)).toFloat()
        val sway = sin(p * 2 * PI).toFloat()
        val wag = sin(p * 6 * PI).toFloat()
        val blink = p in 0.46f..0.53f
        return when (this) {
            BREATHE -> PuppetPose(Pose(tall = 1f + 0.03f * swell), head = 1.5f * swell, eyesShut = blink)
            SWAY -> PuppetPose(Pose(tall = 1f + 0.02f * swell, tilt = 1.5f * sway), tail = 4f * sway, eyesShut = blink)
            NAP -> PuppetPose(Pose(wide = 1.06f, tall = 0.8f + 0.03f * swell), head = -8f, headLow = 0.05f, tail = -12f, eyesShut = true)
            TAIL_WAG -> PuppetPose(Pose(tall = 1f + 0.01f * swell), head = 2f * swell, tail = 13f * wag)
            HOP -> PuppetPose(Pose(up = 0.1f * beat, tall = 1f + 0.03f * swell), tail = 8f * sway, legs = 5f * sway)
            HEAD_TILT -> PuppetPose(head = 11f * swell, tail = 3f * sway)
            STRETCH -> PuppetPose(Pose(wide = 1f + 0.1f * swell, tall = 1f - 0.1f * swell), head = 7f * swell, eyesShut = swell > 0.8f)
            SPIN -> PuppetPose(Pose(up = 0.05f * swell, wide = 1f - 0.8f * abs(sway), turned = p in 0.25f..0.75f))
            TURN_AWAY -> PuppetPose(Pose(tall = 1f + 0.04f * swell, turned = true))
            HELD -> PuppetPose(Pose(up = 0.06f, tilt = 4f * sway), tail = 4f * sway, legs = 4f * sway)
            SETTLE -> PuppetPose(Pose(tall = 1f - 0.06f * swell), headLow = 0.02f * swell)
        }
    }
}

/** Walking: the bob every pet has, with legs that take turns and a tail that swings along. */
fun puppetStep(stride: Stride): PuppetPose {
    val swing = sin(stride.progress.coerceIn(0f, 1f) * stepCount(stride.millis) * PI).toFloat()
    return PuppetPose(stepPose(stride), head = 1.5f * swing, tail = 5f * swing, legs = 9f * swing)
}

/** The motion for each behaviour name the core can send. The core picks the behaviour, never this file. */
fun puppetMotionFor(behaviour: String): PuppetMotion =
    when (behaviour) {
        "nap", "nap_in_favourite_spot", "sleep_curled", "odd_nap" -> PuppetMotion.NAP
        "wag", "eat_happily", "bring_ball", "borrow_icon", "play_with_toy" -> PuppetMotion.TAIL_WAG
        "happy_wiggle", "zoomies", "whistle_dash", "chase_ball" -> PuppetMotion.HOP
        "head_tilt", "ear_perk", "roll_over" -> PuppetMotion.HEAD_TILT
        "stretch", "yawn", "morning_hello" -> PuppetMotion.STRETCH
        "happy_spin" -> PuppetMotion.SPIN
        "comic_huff", "sulky_turn_away" -> PuppetMotion.TURN_AWAY
        "held_up" -> PuppetMotion.HELD
        "soft_landing", "shake_off" -> PuppetMotion.SETTLE
        "idle_sit", "wander" -> PuppetMotion.SWAY
        else -> PuppetMotion.BREATHE
    }

/** Every pose there is, closely sampled: all motions and a walk of one left and one right step. */
fun everyPuppetPose(): List<PuppetPose> {
    val still = PuppetMotion.entries.flatMap { motion -> (0..POSES).map { motion.poseAt(it / POSES.toFloat()) } }
    val steps = (0..POSES).map { puppetStep(Stride(dx = 1, progress = it / POSES.toFloat(), millis = 720)) }
    return still + steps
}

private const val POSES = 60
