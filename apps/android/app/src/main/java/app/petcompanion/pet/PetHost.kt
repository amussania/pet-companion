package app.petcompanion.pet

import app.petcompanion.core.AwayInfo
import app.petcompanion.core.Moment
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetCoreInterface
import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetException
import app.petcompanion.core.PetView
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withContext

/** What to show, numbered so the same behaviour twice in a row still counts as news. */
data class Shown(
    val view: PetView,
    val number: Long,
)

/**
 * The one way the app reaches the shared Rust core. It passes events in and hands back what the
 * core decided; it never decides anything about the pet itself (CLAUDE.md section 3).
 *
 * [worker] must run one task at a time, so events reach the pet in order. [eraseFiles] removes the
 * pet's files without opening them, for when they cannot be read.
 */
class PetHost(
    private val open: (Moment) -> PetCoreInterface,
    private val clock: () -> Moment,
    private val worker: CoroutineDispatcher,
    private val eraseFiles: () -> Unit = {},
) {
    private var core: PetCoreInterface? = null
    private var count = 0L
    private val _shown = MutableStateFlow<Shown?>(null)
    private val _card = MutableStateFlow<PetCard?>(null)

    /** The latest thing to draw. */
    val shown: StateFlow<Shown?> = _shown

    /** The pet on this phone, or null before onboarding. */
    val card: StateFlow<PetCard?> = _card

    /** Runs one call on the core, off the main thread. Throws [PetException] if it did not work. */
    suspend fun <T> ask(block: (PetCoreInterface, Moment) -> T): T =
        withContext(worker) {
            val now = clock()
            val ready = core ?: open(now).also { core = it }
            block(ready, now)
        }

    /** Reads the pet again. */
    suspend fun refresh(): PetCard? {
        val card = ask { core, now -> core.pet(now) }
        _card.value = card
        return card
    }

    /** Tells the pet what happened. Returns false if the core could not answer. */
    suspend fun send(event: PetEvent): Boolean =
        try {
            ask { core, now ->
                val view = core.step(event, now)
                count += 1
                _shown.value = Shown(view, count)
                // A rest or a pause may just have ended by itself.
                if (_card.value?.away != null) _card.value = core.pet(now)
            }
            true
        } catch (_: PetException) {
            false
        }

    /**
     * Asks for the next idle behaviour when the core said to, for as long as this runs. Callers
     * stop it when the screen is off, so an unseen pet costs nothing.
     */
    suspend fun keepLooking() {
        shown.collectLatest { latest ->
            if (latest != null) {
                delay(latest.view.nextStepSecs.toLong() * 1_000L)
                send(PetEvent.Tick)
            }
        }
    }

    /** Starts a rest or a pause (F-33). [days] is null for as long as the person needs. */
    suspend fun beginAway(
        kind: String,
        days: Int?,
    ): AwayInfo? {
        val card = ask { core, now -> core.beginAway(kind, days?.toUInt(), now) }
        _card.value = card
        send(PetEvent.Tick)
        return card.away
    }

    /** Ends a rest or a pause. */
    suspend fun endAway() {
        _card.value = ask { core, now -> core.endAway(now) }
        send(PetEvent.Unlocked)
    }

    /**
     * Removes the whole on-device database and the paintings (X-02). If a file could not be
     * removed this throws and can be called again.
     */
    suspend fun eraseEverything() {
        withContext(worker) {
            val ready = core ?: openOrNull()
            if (ready == null) eraseFiles() else ready.eraseEverything()
            core = null
        }
        _shown.value = null
        _card.value = null
    }

    private fun openOrNull(): PetCoreInterface? =
        try {
            open(clock())
        } catch (_: PetException) {
            null
        }
}
