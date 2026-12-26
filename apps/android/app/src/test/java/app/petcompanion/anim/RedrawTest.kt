package app.petcompanion.anim

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.hypot

class RedrawTest {
    private val redraw = Redraw()

    /** Every pose a motion is asked to draw at the real pace, on a pet of [unit] pixels. */
    private fun drawings(
        motion: Motion,
        unit: Int,
    ): List<Pose> {
        val clock = HandClock()
        val drawn = mutableListOf<Pose>()
        redraw.forget()
        val player =
            MotionPlayer(clock) {
                val pose = motion.poseAt(it)
                if (redraw.needed(pose, unit, last = it == 1f)) drawn += pose
            }
        player.play(motion.millis)
        clock.pass(motion.millis)
        return drawn
    }

    /** The measure is never too small: no corner of the picture moves farther than it says. */
    @Test
    fun noCornerMovesFartherThanTheMeasureSays() {
        val box = spriteBox(192, 192, 816, 1_024)
        val poses = Motion.entries.map { motion -> (0..12).map { motion.poseAt(it / 12f) } }
        for (from in poses.flatten()) {
            for (to in poses.flatten()) {
                if (from.turned != to.turned) continue
                val before = poseMove(from, box.footX, box.bottom, box.unit, mirror = false)
                val after = poseMove(to, box.footX, box.bottom, box.unit, mirror = false)
                val limit = farthestMove(from, to) * box.unit + 0.01f
                for (corner in box.corners()) {
                    val a = before.map(corner.x, corner.y)
                    val b = after.map(corner.x, corner.y)
                    assertTrue("$from to $to", hypot(a.x - b.x, a.y - b.y) <= limit)
                }
            }
        }
    }

    /** The commonest idle look is one slow breath, a few pixels high: a drawing for each pixel at most. */
    @Test
    fun aBreathIsDrawnOnlyWhenItMovesAPixel() {
        assertTrue(drawings(Motion.BREATHE, 192).size in 5..14)
        assertTrue(drawings(Motion.SLEEP, 192).size in 5..14)
    }

    /** Skipping never leaves the pet a little off its resting pose. */
    @Test
    fun everyMotionStillComesToRestExactly() {
        for (motion in Motion.entries) {
            assertEquals("$motion", motion.poseAt(1f), drawings(motion, 192).last())
        }
    }

    @Test
    fun aTurnIsAlwaysDrawnAndTheSamePoseNeverTwice() {
        assertTrue(redraw.needed(Pose(), 192, last = false))
        assertFalse(redraw.needed(Pose(), 192, last = true))
        assertFalse(redraw.needed(Pose(up = 0.001f), 192, last = false))
        assertTrue(redraw.needed(Pose(turned = true), 192, last = false))
        redraw.forget()
        assertTrue(redraw.needed(Pose(turned = true), 192, last = false))
    }

    /** Small changes add up: a slow drift is drawn as soon as it comes to a pixel. */
    @Test
    fun aSlowDriftIsNotLost() {
        val shown = (0..100).count { redraw.needed(Pose(up = it / 1_000f), 200, last = false) }
        assertTrue("$shown", shown in 10..21)
    }
}
