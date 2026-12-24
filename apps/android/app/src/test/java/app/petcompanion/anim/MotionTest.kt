package app.petcompanion.anim

import android.graphics.Bitmap
import android.view.View
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class MotionTest {
    private class NamedAnimator(
        val name: String,
    ) : PetAnimator {
        override val view: View get() = error("not needed")

        override fun play(behaviour: String) = Unit

        override fun show(art: Bitmap?) = Unit

        override fun release() = Unit
    }

    private fun everyPose(motion: Motion): List<Pose> = (0..100).map { motion.poseAt(it / 100f) }

    /** Rule 7: the pet never topples, sinks, shrinks away or jerks about, in any mode. */
    @Test
    fun noMotionLooksLikeAFallOrACollapse() {
        for (motion in Motion.entries) {
            for (pose in everyPose(motion)) {
                assertTrue("$motion leans too far", abs(pose.tilt) <= 15f)
                assertTrue("$motion sinks", pose.up >= 0f && pose.up <= 0.15f)
                assertTrue("$motion flattens", pose.tall >= 0.7f && pose.tall <= 1.1f)
                assertTrue("$motion squashes", pose.wide >= 0.15f && pose.wide <= 1.2f)
            }
        }
    }

    @Test
    fun everyMotionEndsWhereItCanRest() {
        for (motion in Motion.entries) {
            val start = motion.poseAt(0f)
            val end = motion.poseAt(1f)
            assertEquals("$motion", start.up, end.up, 0.001f)
            assertEquals("$motion", start.tilt, end.tilt, 0.01f)
            assertEquals("$motion", start.tall, end.tall, 0.001f)
            assertEquals("$motion", start.wide, end.wide, 0.001f)
            assertEquals("$motion", start.turned, end.turned)
        }
    }

    /** F-15: the grumble is a turned back that lasts about a second, and nothing else. */
    @Test
    fun theGrumbleIsOnlyATurnedBack() {
        assertEquals(Motion.TURN_AWAY, motionFor("comic_huff"))
        assertTrue(everyPose(Motion.TURN_AWAY).all { it.turned && it.tilt == 0f && it.up == 0f })
        assertTrue(Motion.TURN_AWAY.millis <= 1_500)
    }

    /** F-10: a Forever pet floats down softly. */
    @Test
    fun aSoftLandingOnlySettles() {
        assertEquals(Motion.SETTLE, motionFor("soft_landing"))
        assertTrue(everyPose(Motion.SETTLE).all { it.tilt == 0f && it.up == 0f })
    }

    @Test
    fun withoutARiveFileOrRuntimeThePlaceholderIsUsed() {
        val stand = NamedAnimator("placeholder")
        val rive = NamedAnimator("rive")
        assertSame(stand, PetAnimators({ false }, { stand }).animatorFor("dog_medium"))
        assertSame(stand, PetAnimators({ true }, { stand }).animatorFor("dog_medium"))
        assertSame(stand, PetAnimators({ false }, { stand }, { rive }).animatorFor("dog_medium"))
        assertSame(stand, PetAnimators({ true }, { stand }, { null }).animatorFor("dog_medium"))
        assertSame(rive, PetAnimators({ it == "art/cat.riv" }, { stand }, { rive }).animatorFor("cat"))
    }

    /** ADR 0004: a body with a puppet gets it, and every other body gets the sprite. */
    @Test
    fun aPuppetComesBeforeThePlaceholderAndAfterRive() {
        val stand = NamedAnimator("placeholder")
        val cutOut = NamedAnimator("puppet")
        val rive = NamedAnimator("rive")
        val puppet = { id: String -> cutOut.takeIf { id == "cat" } }
        assertSame(cutOut, PetAnimators({ false }, { stand }, puppet = puppet).animatorFor("cat"))
        assertSame(stand, PetAnimators({ false }, { stand }, puppet = puppet).animatorFor("dog_small"))
        assertSame(rive, PetAnimators({ true }, { stand }, { rive }, puppet).animatorFor("cat"))
    }
}
