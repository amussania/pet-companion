package app.petcompanion.anim

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StepsTest {
    private val clock = HandClock()
    private val seen = mutableListOf<Float>()
    private var ends = 0

    private fun start(millis: Long): Steps {
        val steps = Steps(clock)
        steps.run(millis, { seen += it }, { ends += 1 })
        return steps
    }

    /** The idle budget (QC brief s6): never more than 15 drawings in a second. */
    @Test
    fun noMotionStepsMoreThanFifteenTimesASecond() {
        assertTrue(1_000 / STEP_GAP_MILLIS <= 15)
        for (motion in Motion.entries) {
            seen.clear()
            start(motion.millis)
            clock.pass(motion.millis)
            assertTrue("$motion: ${seen.size}", seen.size <= motion.millis * 15 / 1_000 + 1)
        }
    }

    /** Once it is over nothing is waiting, so a resting pet never wakes the phone. */
    @Test
    fun nothingIsLeftRunningAfterTheEnd() {
        start(2_400)
        clock.pass(2_399)
        assertEquals(0, ends)
        assertEquals(1, clock.queued)
        clock.pass(1)
        assertEquals(1, ends)
        assertEquals(0, clock.queued)
        val steps = seen.size
        clock.pass(60_000)
        assertEquals(steps, seen.size)
        assertEquals(1, ends)
    }

    @Test
    fun itGoesFromExactlyZeroToExactlyOneAndNeverBack() {
        start(1_000)
        clock.pass(1_000)
        assertEquals(0f, seen.first(), 0f)
        assertEquals(1f, seen.last(), 0f)
        assertEquals(seen.sorted(), seen)
        assertEquals(0.5f, eased(0.5f), 0.0001f)
    }

    @Test
    fun stoppingForgetsTheRestAndNeverReportsAnEnd() {
        val steps = start(1_000)
        clock.pass(300)
        val shown = seen.size
        assertTrue(steps.stop())
        assertFalse(steps.stop())
        assertEquals(0, clock.queued)
        clock.pass(5_000)
        assertEquals(shown, seen.size)
        assertEquals(0, ends)
    }

    /** A busy phone skips steps. It does not play them late or go on for longer. */
    @Test
    fun aBusyPhoneSkipsToWhereItShouldBe() {
        start(1_000)
        clock.stall(5_000)
        clock.pass(0)
        assertEquals(listOf(0f, 1f), seen)
        assertEquals(1, ends)
        assertEquals(0, clock.queued)
    }

    /** Animations switched off on the phone: one still picture and no timer. */
    @Test
    fun aMotionIsOneStillPictureWhenAnimationsAreOff() {
        clock.moving = false
        MotionPlayer(clock) { seen += it }.play(2_400)
        assertEquals(listOf(0f), seen)
        assertEquals(0, clock.queued)
    }

    @Test
    fun aNewMotionReplacesTheOneBefore() {
        val player = MotionPlayer(clock) { seen += it }
        player.play(2_400)
        clock.pass(500)
        player.play(900)
        assertEquals(1, clock.queued)
        clock.pass(900)
        assertEquals(0, clock.queued)
        assertEquals(1, seen.count { it == 1f })
    }
}
