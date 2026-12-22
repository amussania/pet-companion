package app.petcompanion.flow

import app.petcompanion.R
import app.petcompanion.core.NewPet
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetException
import app.petcompanion.core.PetMode
import app.petcompanion.core.QuizAnswer
import app.petcompanion.pet.PetHost
import app.petcompanion.session.SessionStore
import java.util.UUID

/** Moves between screens. Everything about the pet itself is asked of the core. */
class AppModel(
    private val ui: UiStore,
    private val pets: PetHost,
    private val session: SessionStore,
    private val phone: Phone,
    private val settings: SettingsModel,
    private val lookAtPainting: () -> Unit = {},
) {
    /** Opens the core and picks the first screen. */
    fun start() {
        ui.run {
            try {
                if (session.eraseDue) {
                    settings.finishErasing()
                    return@run
                }
                val card = pets.refresh()
                ui.change { it.copy(signedIn = session.token != null) }
                val first = firstScreen(card, session.token != null)
                val waiting = if (first == Screen.Welcome) waitingDraft(session.waitingConsent) else null
                if (waiting == null) {
                    ui.go(first)
                } else {
                    ui.change { it.copy(draft = waiting) }
                    ui.go(Screen.Parent)
                    ui.say(Note.Line(R.string.app_parent_sent))
                }
                cameToFront()
                phone.planReminders()
            } catch (_: PetException) {
                ui.go(Screen.Broken)
            }
        }
    }

    /** The app came to the front. The core says good morning if this is the first time today (F-12). */
    suspend fun cameToFront() {
        lookAtPainting()
        if (pets.card.value?.met != true) return
        pets.send(PetEvent.Unlocked)
        try {
            // A pause may have ended by itself since last time.
            pets.refresh()
            settings.resumeOverlay()
        } catch (_: PetException) {
            ui.say(Note.Line(R.string.app_error_storage))
        }
    }

    /** Home or Forever, always the person's own choice (X-04). */
    fun chooseMode(mode: PetMode) {
        ui.change { it.copy(draft = it.draft.copy(mode = mode)) }
        ui.go(Screen.NamePet)
    }

    /** The pet's name and body. */
    fun namePet(
        name: String,
        species: String,
        size: String,
    ) {
        ui.change { it.copy(draft = it.draft.copy(name = name.trim(), species = species, size = size)) }
        ui.go(Screen.Quiz(0))
    }

    /** Answers a quiz question, or skips it when [answer] is null (F-02). */
    fun answerQuiz(
        question: String,
        answer: String?,
        index: Int,
        total: Int,
    ) {
        ui.change {
            val answers = if (answer == null) it.draft.answers - question else it.draft.answers + (question to answer)
            it.copy(draft = it.draft.copy(answers = answers))
        }
        if (index + 1 < total) ui.go(Screen.Quiz(index + 1)) else createPet()
    }

    private fun createPet() {
        val draft = ui.now.draft
        val mode = draft.mode ?: return ui.go(Screen.Mode)
        val answers = draft.answers.map { (question, answer) -> QuizAnswer(question, answer) }
        val pet = NewPet(UUID.randomUUID().toString(), draft.name, mode, draft.species ?: "dog", answers)
        ui.run {
            try {
                pets.ask { core, now -> core.createPet(pet, now) }
                pets.refresh()
                ui.go(Screen.Photo(Screen.Meeting))
            } catch (_: PetException) {
                ui.say(Note.Line(R.string.app_error_storage))
            }
        }
    }

    /**
     * Asks the core how the first meeting goes (F-01). It never plays by itself in Forever mode.
     * This does not wait for other work, so the screen is never left without its button.
     */
    suspend fun prepareMeeting() {
        try {
            val plan = pets.ask { core, _ -> core.firstMeeting() }
            ui.change { it.copy(meeting = plan) }
        } catch (_: PetException) {
            ui.say(Note.Line(R.string.app_error_storage))
        }
    }

    /** The person watched the first meeting and wants to go on. */
    fun finishMeeting() {
        ui.run {
            try {
                pets.ask { core, now -> core.finishFirstMeeting(now) }
                pets.refresh()
                pets.send(PetEvent.Unlocked)
                phone.planReminders()
                ui.go(Screen.Overlay(Screen.Notifications(Screen.Room)))
            } catch (_: PetException) {
                ui.say(Note.Line(R.string.app_error_storage))
            }
        }
    }
}

/** Where to start. */
fun firstScreen(
    card: PetCard?,
    signedIn: Boolean,
): Screen =
    when {
        card == null -> if (signedIn) Screen.Mode else Screen.Welcome
        !card.met -> Screen.Meeting
        else -> Screen.Room
    }

/** Where the back button leads, or null to leave the app. [settingsBack] is where settings were opened. */
fun backFrom(
    screen: Screen,
    settingsBack: Screen = Screen.Room,
): Screen? =
    when (screen) {
        is Screen.AgeGate, is Screen.MinorClosed -> Screen.Welcome
        is Screen.Parent -> Screen.AgeGate
        is Screen.Account -> screen.then ?: Screen.Welcome
        is Screen.NamePet -> Screen.Mode
        is Screen.Quiz -> if (screen.index == 0) Screen.NamePet else Screen.Quiz(screen.index - 1)
        is Screen.Photo -> screen.then
        is Screen.Painting -> screen.then
        is Screen.Overlay -> screen.then
        is Screen.Notifications -> screen.then
        is Screen.Battery -> screen.then
        is Screen.Settings -> settingsBack
        is Screen.Away, is Screen.Delete -> Screen.Settings
        is Screen.RemoveHere -> Screen.Delete
        else -> null
    }
