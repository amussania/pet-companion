package app.petcompanion.anim

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class WalkTest {
    private fun everyStep(millis: Long): List<Pose> = (0..400).map { stepPose(Stride(dx = 300, progress = it / 400f, millis = millis)) }

    /** The pet looks where it is going, and straight up or down changes nothing. */
    @Test
    fun thePetFacesTheWayItWalks() {
        for (now in Facing.entries) {
            assertEquals(Facing.LEFT, facingFor(-1, now))
            assertEquals(Facing.RIGHT, facingFor(1, now))
            assertEquals(now, facingFor(0, now))
        }
    }

    /** Left and right are drawn as mirror pictures, and a turned back is the mirror of either. */
    @Test
    fun facingFlipsThePicture() {
        assertFalse("art is drawn facing left", mirrored(Facing.LEFT, turned = false))
        assertTrue(mirrored(Facing.RIGHT, turned = false))
        for (facing in Facing.entries) {
            assertNotEquals(mirrored(facing, turned = false), mirrored(facing, turned = true))
        }
    }

    /** Rule 7: a step is a small bob on straight legs, within the limits of every other motion. */
    @Test
    fun aStepNeverLooksLikeAFall() {
        for (millis in listOf(1L, 200L, 1_000L, 4_000L)) {
            for (pose in everyStep(millis)) {
                assertEquals(0f, pose.tilt, 0f)
                assertFalse(pose.turned)
                assertTrue("sinks", pose.up in 0f..0.15f)
                assertTrue("flattens", pose.tall in 0.9f..1.1f)
                assertTrue("squashes", pose.wide in 0.9f..1.1f)
            }
        }
    }

    /** Whole steps only: the walk starts and ends standing, so there is nothing left to draw after it. */
    @Test
    fun aWalkStartsAndEndsStanding() {
        for (millis in listOf(1L, 359L, 1_000L, 2_345L, 4_000L)) {
            for (progress in listOf(0f, 1f)) {
                val pose = stepPose(Stride(dx = 5, progress = progress, millis = millis))
                assertEquals(0f, pose.up, 0.001f)
                assertEquals(1f, pose.tall, 0.001f)
                assertEquals(1f, pose.wide, 0.001f)
            }
        }
    }

    @Test
    fun aLongerWalkTakesMoreSteps() {
        assertEquals(1, stepCount(1))
        assertTrue(stepCount(4_000) > stepCount(1_000))
        assertTrue("the pet does move", everyStep(1_000).any { abs(it.up) > 0.02f })
    }
}
