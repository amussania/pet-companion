package app.petcompanion.flow

import androidx.annotation.StringRes
import app.petcompanion.R
import app.petcompanion.core.CareSettings
import app.petcompanion.core.FirstMeetingPlan
import app.petcompanion.core.PetMode
import app.petcompanion.net.ConsentClaim
import app.petcompanion.net.PaintingJob
import app.petcompanion.net.Reply
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Every screen in the app. */
sealed interface Screen {
    data object Loading : Screen

    data object Broken : Screen

    data object Welcome : Screen

    data object AgeGate : Screen

    data object MinorClosed : Screen

    data object Parent : Screen

    data class Account(
        val signIn: Boolean,
        val then: Screen? = null,
    ) : Screen

    data object Mode : Screen

    data object NamePet : Screen

    data class Quiz(
        val index: Int,
    ) : Screen

    data class Photo(
        val then: Screen,
    ) : Screen

    data class Painting(
        val then: Screen,
    ) : Screen

    data object Meeting : Screen

    data object Room : Screen

    data class Overlay(
        val then: Screen,
    ) : Screen

    data class Notifications(
        val then: Screen,
    ) : Screen

    data class Battery(
        val then: Screen,
    ) : Screen

    data object Settings : Screen

    data class Away(
        val kind: String,
    ) : Screen

    data object Delete : Screen

    /** Removing the pet from this phone only, with or without an account. */
    data object RemoveHere : Screen

    /** Everything was to be removed, but some files on this phone are still here. */
    data object PhoneLeft : Screen
}

/** A short line under the current screen. */
sealed interface Note {
    /** The backend's own words, from docs/copy. */
    data class Words(
        val text: String,
    ) : Note

    /** One of the app's lines. */
    data class Line(
        @StringRes val id: Int,
    ) : Note

    /** One of the app's lines that has a Home and a Forever version. */
    data class Toned(
        val key: String,
    ) : Note
}

/** What the person has told us so far. Kept in memory only, until the pet is created. */
data class Draft(
    val birthDate: String = "",
    val consent: ConsentClaim? = null,
    val mode: PetMode? = null,
    val name: String = "",
    val species: String? = null,
    val size: String? = null,
    val answers: Map<String, String> = emptyMap(),
)

/** Everything on screen. */
data class Ui(
    val screen: Screen = Screen.Loading,
    val busy: Boolean = false,
    val note: Note? = null,
    val draft: Draft = Draft(),
    val meeting: FirstMeetingPlan? = null,
    val painting: PaintingJob? = null,
    val settings: CareSettings? = null,
    val signedIn: Boolean = false,
    /** The screen settings were opened from, and go back to. */
    val settingsBack: Screen = Screen.Room,
)

/** Holds [Ui] and runs one piece of work at a time, so a double tap never does a thing twice. */
class UiStore(
    private val scope: CoroutineScope,
) {
    private val _state = MutableStateFlow(Ui())

    /** The current state. */
    val state: StateFlow<Ui> = _state

    /** What is on screen now. */
    val now: Ui get() = _state.value

    /** Changes the state. */
    fun change(edit: (Ui) -> Ui) = _state.update(edit)

    /** Moves to a screen and clears the last note. */
    fun go(screen: Screen) = change { it.copy(screen = screen, note = null) }

    /** Shows a line on the current screen. */
    fun say(note: Note?) = change { it.copy(note = note) }

    /** Says why an answer was not a yes. A session that ended means signing in again. */
    fun explain(reply: Reply<*>) {
        if (reply is Reply.Refused && reply.code == "unauthorized") change { it.copy(signedIn = false) }
        say(noteFor(reply))
    }

    /** Runs [work] unless something is already running. */
    fun run(work: suspend () -> Unit): Job? {
        if (now.busy) return null
        change { it.copy(busy = true, note = null) }
        return scope.launch {
            try {
                work()
            } finally {
                change { it.copy(busy = false) }
            }
        }
    }
}

/** The line for an answer that was not a yes: the backend's words, or that we cannot connect. */
fun noteFor(reply: Reply<*>): Note? =
    when (reply) {
        is Reply.Ok -> null
        is Reply.Offline -> Note.Line(R.string.app_error_offline)
        is Reply.Refused -> if (reply.message.isBlank()) Note.Line(R.string.error_unavailable) else Note.Words(reply.message)
    }
