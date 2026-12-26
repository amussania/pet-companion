package app.petcompanion.stage

import app.petcompanion.anim.HandClock
import app.petcompanion.anim.Stride
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WalkerTest {
    private val clock = HandClock()
    private val places = mutableListOf<StagePoint>()
    private val strides = mutableListOf<Stride?>()
    private val walker = Walker({ places += it }, clock) { strides += it }
    private val from = StagePoint(0, 0)
    private val to = StagePoint(500, 1_300)
    private var arrivals = 0

    /** The longest walk there is moves the window and draws a step at most 15 times a second. */
    @Test
    fun aWalkMovesTheWindowAFewTimesASecond() {
        walker.walk(from, to, 4_000) { arrivals += 1 }
        clock.pass(4_000)
        assertTrue("${places.size}", places.size in 40..61)
        assertEquals("one step for each move, and the end", places.size + 1, strides.size)
        clock.pass(60_000)
        assertTrue(places.size <= 61)
        assertEquals(0, clock.queued)
    }

    @Test
    fun aWalkEndsExactlyThereStandingAndArrivesOnce() {
        walker.walk(from, to, 1_000) { arrivals += 1 }
        clock.pass(999)
        assertEquals(0, arrivals)
        assertNotNull(strides.last())
        clock.pass(1)
        assertEquals(from, places.first())
        assertEquals(to, places.last())
        assertNull(strides.last())
        assertEquals(1, arrivals)
    }

    /** A cancelled walk ends its steps and stays where it is, and nothing says it arrived. */
    @Test
    fun aStoppedWalkNeverArrives() {
        walker.walk(from, to, 1_000) { arrivals += 1 }
        clock.pass(400)
        val here = places.last()
        walker.stop()
        walker.stop()
        clock.pass(5_000)
        assertEquals(here, places.last())
        assertEquals(1, strides.count { it == null })
        assertEquals(0, arrivals)
    }

    @Test
    fun aNewWalkReplacesTheOldOneSilently() {
        walker.walk(from, to, 1_000) { arrivals += 100 }
        clock.pass(400)
        walker.walk(places.last(), from, 1_000) { arrivals += 1 }
        clock.pass(1_000)
        assertEquals(from, places.last())
        assertEquals(1, arrivals)
    }

    @Test
    fun withAnimationsOffThePetIsSimplyThere() {
        clock.moving = false
        walker.walk(from, to, 1_000) { arrivals += 1 }
        assertEquals(listOf(to), places)
        assertTrue(strides.isEmpty())
        assertEquals(1, arrivals)
        assertEquals(0, clock.queued)
    }
}
