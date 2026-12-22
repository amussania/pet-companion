package app.petcompanion.stage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TouchClassifierTest {
    private val fingers = TouchClassifier(slop = 10f, strokeLength = 60f)

    @Test
    fun aShortTouchIsATap() {
        fingers.down(0f, 0f)
        assertNull(fingers.move(3f, 3f))
        assertEquals(Touch.Tap, fingers.up())
    }

    @Test
    fun aStrokeIsPettingAndNeverAlsoATap() {
        fingers.down(0f, 0f)
        assertNull(fingers.move(30f, 0f))
        assertEquals(Touch.Stroke, fingers.move(70f, 0f))
        assertNull(fingers.move(90f, 0f))
        assertEquals(Touch.Stroke, fingers.move(140f, 0f))
        assertNull(fingers.up())
    }

    @Test
    fun aStrokeNeverTurnsIntoPickingUp() {
        fingers.down(0f, 0f)
        fingers.move(30f, 0f)
        assertNull(fingers.heldLongEnough())
    }

    @Test
    fun pressAndHoldLiftsCarriesAndDrops() {
        fingers.down(0f, 0f)
        assertEquals(Touch.PickUp, fingers.heldLongEnough())
        assertEquals(Touch.Carry(5f, -7f), fingers.move(5f, -7f))
        assertEquals(Touch.Drop, fingers.up())
    }

    /** F-10: whatever interrupts, the pet is always put down. */
    @Test
    fun aLiftedPetIsPutDownWhenTheTouchIsCancelled() {
        fingers.down(0f, 0f)
        fingers.heldLongEnough()
        assertEquals(Touch.Drop, fingers.up(cancelled = true))
    }

    @Test
    fun aCancelledTouchIsNotATap() {
        fingers.down(0f, 0f)
        assertNull(fingers.up(cancelled = true))
        assertNull(fingers.heldLongEnough())
    }
}
