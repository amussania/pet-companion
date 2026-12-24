package app.petcompanion.anim.puppet

import app.petcompanion.anim.Stride
import app.petcompanion.anim.motionFor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class PuppetPoseTest {
    // Every behaviour name in core/crates/pet-model/src/behaviour.rs.
    private val behaviours =
        """
        idle_sit wander stretch yawn nap nap_in_favourite_spot wag happy_wiggle roll_over head_tilt ear_perk
        play_with_toy zoomies comic_huff sulky_turn_away whistle_dash sit_by_bowl eat_happily purr sleep_curled
        morning_hello happy_spin held_up shake_off soft_landing chase_ball bring_ball odd_nap borrow_icon
        """.trim().split(Regex("\\s+"))

    private fun everyPose(motion: PuppetMotion): List<PuppetPose> = (0..200).map { motion.poseAt(it / 200f) }

    private fun everyStep(millis: Long): List<PuppetPose> =
        (0..400).map { puppetStep(Stride(dx = -300, progress = it / 400f, millis = millis)) }

    /** Rule 7: nothing leans far, sinks, goes flat or jerks, in the whole pet or in any part of it. */
    private fun assertGentle(
        name: String,
        poses: List<PuppetPose>,
    ) {
        for (pose in poses) {
            val whole = pose.whole
            assertTrue("$name leans", abs(whole.tilt) <= 15f)
            assertTrue("$name sinks", whole.up in 0f..0.15f)
            assertTrue("$name flattens", whole.tall in 0.7f..1.1f)
            assertTrue("$name squashes", whole.wide in 0.15f..1.2f)
            assertTrue("$name drops its head", pose.headLow in 0f..0.06f)
            for (part in Part.entries) {
                // The lean of the whole pet and of its part together: what is really seen.
                assertTrue("$name turns its $part", abs(whole.tilt) + abs(pose.turnOf(part)) <= 15f)
            }
        }
        // No shiver: from one frame to the next nothing turns more than a little.
        for ((before, after) in poses.zipWithNext()) {
            for (part in Part.entries) {
                assertTrue("$name jerks its $part", abs(after.turnOf(part) - before.turnOf(part)) <= 2f)
            }
        }
    }

    @Test
    fun noPuppetPoseLooksLikeAFallFearOrACollapse() {
        for (motion in PuppetMotion.entries) assertGentle("$motion", everyPose(motion))
        for (millis in listOf(300L, 1_000L, 4_000L)) assertGentle("walk", everyStep(millis))
    }

    @Test
    fun everyPuppetMotionEndsWhereItStarted() {
        for (motion in PuppetMotion.entries) assertSamePose("$motion", motion.poseAt(0f), motion.poseAt(1f))
    }

    @Test
    fun aPuppetWalkStartsAndEndsStanding() {
        for (millis in listOf(1L, 1_000L, 2_345L, 4_000L)) {
            for (progress in listOf(0f, 1f)) {
                assertSamePose("walk", PuppetPose(), puppetStep(Stride(dx = 9, progress = progress, millis = millis)))
            }
        }
    }

    /** F-16: a nap is low, slow and has its eyes shut from start to end. */
    @Test
    fun aNapIsLowWithItsEyesShut() {
        for (name in listOf("nap", "nap_in_favourite_spot", "sleep_curled", "odd_nap")) {
            assertEquals(PuppetMotion.NAP, puppetMotionFor(name))
        }
        assertTrue(everyPose(PuppetMotion.NAP).all { it.eyesShut && it.whole.tall < 0.9f && it.whole.up == 0f })
        assertTrue("breathes slowly", PuppetMotion.NAP.millis >= PuppetMotion.BREATHE.millis)
    }

    /** A blink is short, and the eyes are open before and after it. */
    @Test
    fun anIdlePetBlinks() {
        for (motion in listOf(PuppetMotion.BREATHE, PuppetMotion.SWAY)) {
            val shut = everyPose(motion).count { it.eyesShut } / 201f * motion.millis
            assertTrue("$motion blinks for $shut ms", shut in 80f..350f)
            assertFalse(motion.poseAt(0f).eyesShut)
            assertFalse(motion.poseAt(1f).eyesShut)
        }
    }

    /** F-14: a wag moves the tail both ways and leaves the pet standing. */
    @Test
    fun aWagIsInTheTail() {
        assertEquals(PuppetMotion.TAIL_WAG, puppetMotionFor("wag"))
        val turns = everyPose(PuppetMotion.TAIL_WAG).map { it.turnOf(Part.TAIL) }
        assertTrue(turns.max() > 8f && turns.min() < -8f)
        assertTrue(everyPose(PuppetMotion.TAIL_WAG).all { it.whole.tilt == 0f && it.whole.up == 0f })
    }

    /** F-15: the grumble is still only a turned back. */
    @Test
    fun theGrumbleIsOnlyATurnedBack() {
        for (name in listOf("comic_huff", "sulky_turn_away")) assertEquals(PuppetMotion.TURN_AWAY, puppetMotionFor(name))
        assertTrue(everyPose(PuppetMotion.TURN_AWAY).all { it.whole.turned && it.whole.tilt == 0f && it.whole.up == 0f })
        assertTrue(PuppetMotion.TURN_AWAY.millis <= 1_500)
    }

    /** F-10: a Forever pet floats down softly. */
    @Test
    fun aSoftLandingOnlySettles() {
        assertEquals(PuppetMotion.SETTLE, puppetMotionFor("soft_landing"))
        assertTrue(everyPose(PuppetMotion.SETTLE).all { it.whole.tilt == 0f && it.whole.up == 0f })
    }

    /** Unknown names rest, as they do for the sprite. No name the core sends is turned into a surprise. */
    @Test
    fun unknownNamesBreatheAndTurnedBacksMatchTheSprite() {
        assertEquals(PuppetMotion.BREATHE, puppetMotionFor("something_new"))
        for (name in behaviours) {
            val sprite = motionFor(name).poseAt(0f).turned
            assertEquals(name, sprite, puppetMotionFor(name).poseAt(0f).whole.turned)
        }
    }

    private fun assertSamePose(
        name: String,
        one: PuppetPose,
        other: PuppetPose,
    ) {
        assertEquals(name, one.whole.up, other.whole.up, 0.001f)
        assertEquals(name, one.whole.tilt, other.whole.tilt, 0.01f)
        assertEquals(name, one.whole.tall, other.whole.tall, 0.001f)
        assertEquals(name, one.whole.wide, other.whole.wide, 0.001f)
        assertEquals(name, one.whole.turned, other.whole.turned)
        assertEquals(name, one.headLow, other.headLow, 0.001f)
        assertEquals(name, one.eyesShut, other.eyesShut)
        for (part in Part.entries) assertEquals("$name $part", one.turnOf(part), other.turnOf(part), 0.01f)
    }
}
