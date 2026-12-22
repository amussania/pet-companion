package app.petcompanion.pet

import app.petcompanion.FakeCore
import app.petcompanion.card
import app.petcompanion.core.AwayInfo
import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class PetHostTest {
    private var opened = 0

    private fun TestScope.host(core: FakeCore): PetHost =
        PetHost(
            open = {
                opened += 1
                core
            },
            clock = { momentOf(0L, 0, false) },
            worker = StandardTestDispatcher(testScheduler),
        )

    @Test
    fun theCoreIsOpenedOnceAndTheSameAnswerTwiceIsStillNews() =
        runTest {
            val pets = host(FakeCore())
            assertTrue(pets.send(PetEvent.Tap))
            val first = pets.shown.value
            assertTrue(pets.send(PetEvent.Tap))
            assertEquals(1, opened)
            assertEquals(first?.view, pets.shown.value?.view)
            assertEquals(2L, pets.shown.value?.number)
        }

    @Test
    fun itLooksAgainOnlyWhenTheCoreSaidTo() =
        runTest {
            val core = FakeCore()
            val pets = host(core)
            pets.send(PetEvent.Tap)
            val looking = launch { pets.keepLooking() }
            advanceTimeBy(24_000)
            assertEquals(listOf("Tap"), core.log)
            advanceTimeBy(2_000)
            assertEquals(listOf("Tap", "Tick"), core.log)
            advanceTimeBy(25_000)
            assertEquals(listOf("Tap", "Tick", "Tick"), core.log)
            looking.cancel()
        }

    @Test
    fun afterErasingNothingOfThePetIsLeftInMemory() =
        runTest {
            val pets = host(FakeCore())
            pets.refresh()
            pets.send(PetEvent.Tap)
            pets.eraseEverything()
            assertNull(pets.card.value)
            assertNull(pets.shown.value)
        }

    @Test
    fun aFailedEraseIsReportedAndCanBeTriedAgain() =
        runTest {
            val core = FakeCore()
            val pets = host(core)
            pets.refresh()
            core.eraseFails = true
            try {
                pets.eraseEverything()
                fail("a failed erase must not look like success")
            } catch (_: PetException.Storage) {
                assertFalse(pets.card.value == null)
            }
            core.eraseFails = false
            pets.eraseEverything()
            assertNull(pets.card.value)
        }

    /** X-02: even a database that cannot be opened can be removed. */
    @Test
    fun whatCannotBeOpenedCanStillBeErased() =
        runTest {
            var erased = 0
            val pets =
                PetHost(
                    open = { throw PetException.Storage("damaged") },
                    clock = { momentOf(0L, 0, false) },
                    worker = StandardTestDispatcher(testScheduler),
                    eraseFiles = { erased += 1 },
                )
            pets.eraseEverything()
            assertEquals(1, erased)
        }

    /** F-33: when a rest ends by itself, the room hears of it. */
    @Test
    fun aRestThatEndedByItselfIsNoticed() =
        runTest {
            val core = FakeCore(card(away = AwayInfo("rest", 1L)))
            val pets = host(core)
            assertEquals("rest", pets.refresh()?.away?.kind)
            core.card = card()
            pets.send(PetEvent.Tick)
            assertNull(pets.card.value?.away)
        }
}
