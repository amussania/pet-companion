package app.petcompanion.anim

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SpriteBoxTest {
    // Tall, wide and square pictures. The first is the size of a real cut-out painting.
    private val pictures = listOf(816 to 1_024, 1_024 to 500, 512 to 512, 200 to 1_024, 1 to 1)

    // The overlay's window, the room's, and the first meeting's wide one.
    private val views = listOf(264 to 264, 352 to 352, 1_080 to 770, 300 to 900)

    private val steps = (0..40).map { stepPose(Stride(dx = 9, progress = it / 40f, millis = 1_000)) }
    private val poses = Motion.entries.flatMap { motion -> (0..100).map { motion.poseAt(it / 100f) } } + steps

    @Test
    fun thePictureKeepsItsShape() {
        for ((width, height) in pictures) {
            val box = spriteBox(264, 264, width, height)
            assertEquals(width.toFloat() / height, box.width / box.height, 0.01f)
        }
    }

    /** Free-standing: no corner of the picture is ever cut off, in any motion or step, either way round. */
    @Test
    fun noMotionPushesThePictureOutOfItsWindow() {
        for ((viewWidth, viewHeight) in views) {
            for ((width, height) in pictures) {
                val box = spriteBox(viewWidth, viewHeight, width, height)
                for (pose in poses) {
                    for (mirror in listOf(false, true)) {
                        val move = poseMove(pose, box.footX, box.bottom, box.unit, mirror)
                        for (corner in box.corners()) {
                            val at = move.map(corner.x, corner.y)
                            assertTrue("$width x $height $pose x=${at.x}", at.x in 0f..viewWidth.toFloat())
                            assertTrue("$width x $height $pose y=${at.y}", at.y in 0f..viewHeight.toFloat())
                        }
                    }
                }
            }
        }
    }

    /** Free-standing also means not tiny: a normal picture fills well over half its window. */
    @Test
    fun thePictureIsAsBigAsTheMotionsAllow() {
        assertTrue(spriteBox(264, 264, 816, 1_024).height > 264 * 0.7f)
        assertTrue(spriteBox(264, 264, 512, 512).height > 264 * 0.6f)
    }

    /** The feet stay on one line whatever the shape, so the pet does not hop when its picture changes. */
    @Test
    fun everyPictureStandsOnTheSameGround() {
        val ground = pictures.map { (width, height) -> spriteBox(264, 264, width, height).bottom }
        assertEquals(1, ground.toSet().size)
    }

    @Test
    fun aMirroredPictureStaysInPlace() {
        val box = spriteBox(264, 264, 816, 1_024)
        val move = poseMove(Pose(), box.footX, box.bottom, box.unit, mirror = true)
        assertEquals(box.right, move.map(box.left, box.top).x, 0.01f)
        assertEquals(box.left, move.map(box.right, box.top).x, 0.01f)
        assertEquals(box.top, move.map(box.left, box.top).y, 0.01f)
    }

    @Test
    fun oneMoveAfterAnotherIsTheSameAsBothInTurn() {
        val first = moveAbout(30f, 40f, 1.1f, 0.9f, 12f)
        val second = moveAbout(-5f, 60f, -0.7f, 1.2f, -8f)
        val halfway = first.map(17f, 23f)
        assertEquals(second.map(halfway.x, halfway.y).x, first.then(second).map(17f, 23f).x, 0.001f)
        assertEquals(second.map(halfway.x, halfway.y).y, first.then(second).map(17f, 23f).y, 0.001f)
    }

    /** Before the window has a size there is nothing to place, and nothing breaks. */
    @Test
    fun anEmptyWindowOrPictureGivesAnEmptyBox() {
        assertEquals(0f, spriteBox(0, 0, 816, 1_024).height, 0f)
        assertEquals(0f, spriteBox(264, 264, 0, 0).width, 0f)
    }
}
