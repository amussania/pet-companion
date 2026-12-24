package app.petcompanion.anim.puppet

import app.petcompanion.anim.Facing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PuppetTest {
    // The shape tools/puppet_layers.py writes.
    private val manifest =
        """
        {"version": 1, "faces": "left", "width": 400, "height": 512, "layers": [
          {"part": "body", "file": "body.png", "x": 40, "y": 200, "width": 330, "height": 280, "pivot_x": 200, "pivot_y": 512, "z": 1},
          {"part": "tail", "file": "tail.png", "x": 300, "y": 170, "width": 100, "height": 110, "pivot_x": 340, "pivot_y": 270, "z": 0},
          {"part": "legs", "file": "legs_1.png", "x": 50, "y": 390, "width": 100, "height": 110, "pivot_x": 100, "pivot_y": 400, "z": 2},
          {"part": "legs", "file": "legs_2.png", "x": 180, "y": 390, "width": 90, "height": 122, "pivot_x": 220, "pivot_y": 400, "z": 2},
          {"part": "eyelids", "file": "eyelids.png", "x": 95, "y": 95, "width": 40, "height": 34, "pivot_x": 160, "pivot_y": 235, "z": 4},
          {"part": "head", "file": "head.png", "x": 0, "y": 0, "width": 310, "height": 240, "pivot_x": 160, "pivot_y": 235, "z": 3}
        ]}
        """.trimIndent()

    private val puppet = requireNotNull(readPuppet(manifest))

    @Test
    fun layersAreDrawnFromBackToFront() {
        assertEquals(
            listOf("tail.png", "body.png", "legs_1.png", "legs_2.png", "head.png", "eyelids.png"),
            puppet.layers.map { it.file },
        )
        assertEquals(Facing.LEFT, puppet.faces)
        assertEquals(Facing.RIGHT, readPuppet(manifest.replace("\"left\"", "\"right\""))?.faces)
    }

    /** Anything wrong means no puppet at all, and then the sprite is shown. */
    @Test
    fun aBrokenManifestIsNoPuppet() {
        val broken =
            listOf(
                "",
                "[]",
                "{}",
                manifest.replace("\"version\": 1", "\"version\": 2"),
                manifest.replace("\"left\"", "\"up\""),
                manifest.replace("\"part\": \"tail\"", "\"part\": \"wing\""),
                manifest.replace("\"part\": \"body\"", "\"part\": \"tail\""),
                manifest.replace("\"part\": \"head\"", "\"part\": \"tail\""),
                manifest.replace("tail.png", "../tail.png"),
                manifest.replace("\"width\": 400", "\"width\": 40000"),
                manifest.replace("\"x\": 300", "\"x\": 301"),
                manifest.replace("\"height\": 110", "\"height\": 0"),
                manifest.replace("\"pivot_y\": 270", "\"pivot_y\": 9000"),
                manifest.replace("\"file\": \"head.png\", ", ""),
            )
        assertNotNull(readPuppet(manifest))
        for (text in broken) assertNull(text, readPuppet(text))
    }

    /** Free-standing, like the sprite: no layer is ever cut off by the window, either way round. */
    @Test
    fun noLayerLeavesTheWindowInAnyPose() {
        for ((viewWidth, viewHeight) in listOf(264 to 264, 352 to 352, 1_080 to 770, 300 to 900)) {
            val place = placePuppet(puppet, viewWidth, viewHeight)
            for (pose in everyPuppetPose()) {
                for (facing in Facing.entries) {
                    for (layer in puppet.layers) {
                        for (corner in layer.corners()) {
                            val at = layerMove(puppet, layer, pose, place, facing).map(corner.x, corner.y)
                            assertTrue("${layer.file} $pose x=${at.x}", at.x in 0f..viewWidth.toFloat())
                            assertTrue("${layer.file} $pose y=${at.y}", at.y in 0f..viewHeight.toFloat())
                        }
                    }
                }
            }
        }
        assertTrue("not tiny", placePuppet(puppet, 264, 264).scale * puppet.height > 264 * 0.6f)
        assertEquals(0f, placePuppet(puppet, 0, 0).scale, 0f)
    }

    /** At rest every layer is where the drawing had it, so the seams do not show. */
    @Test
    fun aRestingPuppetIsTheWholeDrawing() {
        val place = placePuppet(puppet, 264, 264)
        val moves = puppet.layers.map { layerMove(puppet, it, PuppetPose(), place, Facing.LEFT) }
        for (move in moves) {
            assertEquals(moves[0].map(10f, 20f).x, move.map(10f, 20f).x, 0.01f)
            assertEquals(moves[0].map(390f, 500f).y, move.map(390f, 500f).y, 0.01f)
        }
        assertEquals("feet on the ground line", 264 * 0.9f, moves[0].map(200f, 512f).y, 0.01f)
    }

    /** The lids stay on the eyes when the head moves, whatever pivot the file gives them. */
    @Test
    fun eyelidsMoveWithTheHead() {
        val moved = requireNotNull(readPuppet(manifest.replaceFirst("\"pivot_x\": 160", "\"pivot_x\": 5")))
        val place = placePuppet(moved, 264, 264)
        val pose = PuppetMotion.NAP.poseAt(0.3f)
        val head = moved.layers.first { it.part == Part.HEAD }
        val lids = moved.layers.first { it.part == Part.EYELIDS }
        assertEquals(layerMove(moved, head, pose, place, Facing.LEFT), layerMove(moved, lids, pose, place, Facing.LEFT))
    }

    /** Two pairs of legs step against each other. */
    @Test
    fun legsTakeTurns() {
        val place = placePuppet(puppet, 264, 264)
        val pose = PuppetPose(legs = 8f)
        val (one, two) = puppet.layers.filter { it.part == Part.LEGS }.map { layerMove(puppet, it, pose, place, Facing.LEFT) }
        assertTrue(one.b * two.b < 0f)
    }
}
