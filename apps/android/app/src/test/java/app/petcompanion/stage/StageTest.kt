package app.petcompanion.stage

import app.petcompanion.core.PetEvent
import app.petcompanion.view
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class StageTest {
    private val screen = StageSize(width = 1_080, height = 2_400, pet = 264)

    /** A stage that arrives only when the test says so. */
    private class FakeStage(
        override var size: StageSize,
    ) : PetStage {
        override var here = StagePoint(0, 0)
        var ball: StagePoint? = null
        var goal: StagePoint? = null
        var arrive: (() -> Unit)? = null
        val played = mutableListOf<String>()

        override fun walkTo(
            point: StagePoint,
            millis: Long,
            arrived: () -> Unit,
        ) {
            goal = point
            arrive = arrived
        }

        override fun placeAt(point: StagePoint) {
            here = point
        }

        override fun showBall(point: StagePoint?) {
            ball = point
        }

        override fun play(behaviour: String) {
            played += behaviour
        }
    }

    private val stage = FakeStage(screen)
    private val sent = mutableListOf<PetEvent>()
    private val director = PetDirector(stage, { sent += it }, Random(7))

    @Test
    fun theFavouriteSpotSurvivesATripThroughThousandths() {
        for (x in 0..1_000 step 40) {
            val point = screen.fromThousandths(x, 1_000 - x)
            // To the pixel. The thousandths themselves may round by one on a narrow screen.
            val saved = screen.toThousandths(point)
            assertEquals(point, screen.fromThousandths(saved.x, saved.y))
        }
    }

    @Test
    fun noPlaceIsEverOffTheScreen() {
        val random = Random(1)
        val spot = screen.fromThousandths(880, 600)
        for (size in listOf(screen, StageSize(2_400, 1_080, 264), StageSize(200, 200, 264))) {
            for (place in listOf("here", "home_spot", "bowl", "person", "roam", "somewhere", "edge", "unknown")) {
                val point = pointFor(place, size.inside(spot), StagePoint(5_000, -9), size, random)
                assertEquals(place, size.inside(point), point)
            }
        }
    }

    /** AV, 2026-12-24: a roaming pet may go anywhere on the screen, not only its lower part. */
    @Test
    fun roamingCoversTheWholeScreen() {
        val random = Random(3)
        val goals = List(2_000) { pointFor("roam", StagePoint(0, 0), StagePoint(0, 0), screen, random) }
        val right = screen.width - screen.pet
        val low = screen.height - screen.pet
        for (column in 0..3) {
            for (row in 0..3) {
                val across = right * column / 4..right * (column + 1) / 4
                val down = low * row / 4..low * (row + 1) / 4
                assertTrue("column $column, row $row", goals.any { it.x in across && it.y in down })
            }
        }
    }

    @Test
    fun aWalkHasASteadyPaceAndAnEnd() {
        val far = walkMillis(StagePoint(0, 0), StagePoint(816, 2_136), screen, hurried = false)
        assertTrue(far in 1L..4_000L)
        assertEquals(0L, walkMillis(StagePoint(5, 5), StagePoint(5, 5), screen, hurried = false))
    }

    /** F-06: the first time it is drawn, the pet is already at its spot. */
    @Test
    fun thePetStartsAtItsFavouriteSpot() {
        director.show(view("idle_sit"))
        assertEquals(screen.fromThousandths(880, 600), stage.here)
    }

    /** F-17: throw, chase, reach, bring back. */
    @Test
    fun theBallIsReachedOnlyWhenThePetArrives() {
        director.show(view("idle_sit"))
        director.throwBall()
        assertEquals(listOf<PetEvent>(PetEvent.BallThrown), sent)
        assertNotNull(stage.ball)
        director.show(view("chase_ball"))
        assertEquals(stage.ball, stage.goal)
        assertEquals(1, sent.size)
        stage.arrive?.invoke()
        assertEquals(PetEvent.BallReached, sent.last())
        assertNull(stage.ball)
    }

    /** A sleeping or resting pet does not chase; the ball just goes away. */
    @Test
    fun aBallNobodyChasesIsTidiedAway() {
        director.show(view("sleep_curled", "home_spot"))
        director.throwBall()
        director.show(view("sleep_curled", "home_spot"))
        assertNull(stage.ball)
        stage.arrive?.invoke()
        assertEquals(listOf<PetEvent>(PetEvent.BallThrown), sent)
    }

    /** F-10: a lifted pet follows only the finger, and its new spot is where it was put. */
    @Test
    fun aLiftedPetStaysInTheHandUntilItIsDropped() {
        director.show(view("idle_sit"))
        director.pickUp()
        stage.goal = null
        director.show(view("held_up", "roam"))
        assertNull(stage.goal)
        director.carry(-5_000, 0)
        assertEquals(0, stage.here.x)
        director.drop()
        assertEquals(PetEvent.PickedUp, sent[0])
        assertEquals(0, (sent[1] as PetEvent.Dropped).x.toInt())
    }

    @Test
    fun sendingThePetHomeKeepsItsFavouriteSpot() {
        director.show(view("idle_sit"))
        director.pickUp()
        director.carry(-500, 500)
        director.dropAtHome()
        assertEquals(PetEvent.Dropped(880u, 600u), sent.last())
    }

    /** The screen can go off with the pet in the hand: it is put down where it lives. */
    @Test
    fun aHeldPetIsPutDownWhenItsWindowCloses() {
        director.letGo()
        assertTrue(sent.isEmpty())
        director.pickUp()
        director.letGo()
        director.letGo()
        assertEquals(2, sent.size)
        assertTrue(sent[1] is PetEvent.Dropped)
    }
}
