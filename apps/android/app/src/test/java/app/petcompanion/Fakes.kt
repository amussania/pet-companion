package app.petcompanion

import app.petcompanion.core.AwayInfo
import app.petcompanion.core.CareSettings
import app.petcompanion.core.FirstMeetingPlan
import app.petcompanion.core.Moment
import app.petcompanion.core.NewPet
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetCoreInterface
import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetException
import app.petcompanion.core.PetMode
import app.petcompanion.core.PetReminder
import app.petcompanion.core.PetView
import app.petcompanion.flow.Phone
import app.petcompanion.net.HttpAnswer
import app.petcompanion.net.HttpCall
import app.petcompanion.net.Transport
import app.petcompanion.session.SessionStore

/** A pet card with quiet defaults. */
fun card(
    met: Boolean = true,
    away: AwayInfo? = null,
    mode: PetMode = PetMode.HOME,
): PetCard =
    PetCard(
        id = "11111111-1111-4111-8111-111111111111",
        name = "Bruno",
        mode = mode,
        modeCode = mode.name.lowercase(),
        species = "dog",
        templateId = "dog_medium",
        artPath = null,
        paintingJobId = null,
        met = met,
        daysTogether = 3u,
        away = away,
        feeding = mode == PetMode.HOME,
    )

/** What the core might say to show. */
fun view(
    behaviour: String,
    place: String = "here",
    nextStepSecs: Int = 25,
): PetView =
    PetView(
        behaviour = behaviour,
        place = place,
        textKey = "pet.does.$behaviour.home",
        haptic = "still",
        spotX = 880u,
        spotY = 600u,
        peckish = false,
        visible = true,
        nextStepSecs = nextStepSecs.toUInt(),
        daysTogether = 3u,
    )

/** Stands in for the Rust core, which JVM tests cannot load. It only writes down what it was told. */
class FakeCore(
    var card: PetCard? = card(),
) : PetCoreInterface {
    val log = mutableListOf<String>()
    var eraseFails = false
    var saved =
        CareSettings(
            remindersOn = true,
            sleepOn = true,
            bedtimeMinute = 1350u,
            wakeMinute = 420u,
            quietStartMinute = 1380u,
            quietEndMinute = 480u,
            dinnerStartMinute = 1170u,
            dinnerEndMinute = 1350u,
            vibrationOn = true,
            overlayOn = false,
            feedingOn = true,
        )

    override fun artDir(): String = "art"

    override fun beginAway(
        kind: String,
        days: UInt?,
        moment: Moment,
    ): PetCard {
        log += "away $kind $days"
        return card(away = AwayInfo(kind, null)).also { card = it }
    }

    override fun claimReminder(moment: Moment): PetReminder? = null

    override fun createPet(
        newPet: NewPet,
        moment: Moment,
    ): PetCard {
        log += "create ${newPet.name} ${newPet.mode} ${newPet.answers.size}"
        return card(met = false, mode = newPet.mode).also { card = it }
    }

    override fun endAway(moment: Moment): PetCard = card().also { card = it }

    override fun eraseEverything() {
        log += "erase"
        if (eraseFails) throw PetException.Storage("busy")
        card = null
    }

    override fun exportMemories(): String = if (card == null) throw PetException.NoPet("no pet") else "{}"

    override fun finishFirstMeeting(moment: Moment) {
        log += "met"
    }

    override fun firstMeeting(): FirstMeetingPlan = FirstMeetingPlan(true, listOf("wag"), "pet.first_meeting.home")

    override fun nextReminderCheck(moment: Moment): Long? = null

    override fun paintingReady(
        templateId: String,
        artFile: String,
    ): PetCard {
        log += "painting ready $artFile"
        return card()
    }

    override fun paintingStarted(jobId: String) {
        log += "painting $jobId"
    }

    override fun paintingRemoved(): PetCard {
        log += "painting removed"
        return card()
    }

    override fun pet(moment: Moment): PetCard? = card

    override fun saveSettings(settings: CareSettings) {
        saved = settings
    }

    override fun settings(): CareSettings = saved.copy()

    override fun step(
        event: PetEvent,
        moment: Moment,
    ): PetView {
        log += event::class.java.simpleName
        return view("wag")
    }
}

/** Answers every call from a list, in order, and remembers what was asked. */
class FakeTransport(
    private vararg val answers: Pair<Int, String>,
) : Transport {
    val calls = mutableListOf<HttpCall>()

    override fun send(call: HttpCall): HttpAnswer {
        val (status, body) = answers[calls.size]
        calls += call
        return HttpAnswer(status, body.toByteArray())
    }
}

/** A session kept in memory. */
class FakeSession(
    override var token: String? = "token",
) : SessionStore {
    override var waitingConsent: String? = null
    override var eraseDue = false

    override fun save(token: String) {
        this.token = token
    }

    override fun clear() {
        token = null
        waitingConsent = null
        eraseDue = false
    }
}

/** A phone that writes down what it was asked. */
class FakePhone(
    var mayDraw: Boolean = true,
) : Phone {
    val log = mutableListOf<String>()

    override fun canDrawOverApps(): Boolean = mayDraw

    override fun mayNotify(): Boolean = true

    override fun showOverlay() {
        log += "show"
    }

    override fun hideOverlay() {
        log += "hide"
    }

    override suspend fun planReminders() {
        log += "plan"
    }

    override fun clearReminder() {
        log += "clear"
    }

    override fun cancelReminders() {
        log += "cancel"
    }
}
