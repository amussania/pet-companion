package app.petcompanion.flow

import app.petcompanion.FakeCore
import app.petcompanion.FakePhone
import app.petcompanion.FakeSession
import app.petcompanion.FakeTransport
import app.petcompanion.R
import app.petcompanion.card
import app.petcompanion.core.FirstMeetingPlan
import app.petcompanion.core.PetMode
import app.petcompanion.net.ConsentClaim
import app.petcompanion.net.HttpAnswer
import app.petcompanion.net.PaintingJob
import app.petcompanion.net.PetApi
import app.petcompanion.net.Transport
import app.petcompanion.pet.PetHost
import app.petcompanion.pet.momentOf
import app.petcompanion.ui.startsAtOpen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.time.LocalDate
import java.util.zip.ZipInputStream

class FlowTest {
    /** The screens' logic with everything around it faked. Work runs at once. */
    private class Setup(
        net: Transport,
        val core: FakeCore = FakeCore(),
        val session: FakeSession = FakeSession(),
        val phone: FakePhone = FakePhone(),
    ) {
        val ui = UiStore(CoroutineScope(Dispatchers.Unconfined))
        val pets = PetHost({ core }, { momentOf(0L, 0, false) }, Dispatchers.Unconfined)
        private val api = PetApi("https://api.example", net, { session.token }, Dispatchers.Unconfined)
        val account = AccountModel(ui, api, session)
        val studio = StudioModel(ui, api, pets)
        val settings = SettingsModel(ui, api, pets, session, phone, Dispatchers.Unconfined)
        val model = AppModel(ui, pets, session, phone, settings)
    }

    private fun age(
        needsParent: Boolean,
        open: Boolean,
    ) = 200 to """{"parental_consent_required":$needsParent,"signup_open":$open}"""

    @Test
    fun birthDatesAreRealAndPast() {
        val today = LocalDate.of(2026, 12, 22)
        assertEquals("1990-02-07", birthDate("7", "2", "1990", today))
        for ((day, month, year) in listOf(listOf("31", "2", "1990"), listOf("1", "1", "2027"), listOf("", "1", "1990"))) {
            assertNull(birthDate(day, month, year, today))
        }
        assertNull(birthDate("1", "1", "190", today))
    }

    /** Rule 11: nobody reaches the account screen without passing the age gate's answer. */
    @Test
    fun theAgeGateLeadsWhereTheBackendSays() {
        val cases =
            listOf(
                age(needsParent = false, open = true) to Screen.Account(signIn = false),
                age(needsParent = true, open = true) to Screen.Parent,
                age(needsParent = true, open = false) to Screen.MinorClosed,
            )
        for ((answer, screen) in cases) {
            val app = Setup(FakeTransport(answer))
            app.account.checkAge("2010-01-01")
            assertEquals(screen, app.ui.now.screen)
        }
    }

    @Test
    fun whenAParentCannotBeAskedYetTheAppSaysSoAndMovesNowhere() {
        val app = Setup(FakeTransport(503 to """{"error":{"code":"unavailable","message":"Later."}}"""))
        app.ui.go(Screen.Parent)
        app.account.askParent("parent@example.com")
        assertEquals(Screen.Parent, app.ui.now.screen)
        assertEquals(Note.Line(R.string.app_parent_unavailable), app.ui.now.note)
        assertNull(app.ui.now.draft.consent)
    }

    @Test
    fun skippedQuizQuestionsAreLeftOut() {
        val app = Setup(FakeTransport(), core = FakeCore(card = null))
        app.model.chooseMode(PetMode.FOREVER)
        app.model.namePet(" Bruno ", "dog", "medium")
        app.model.answerQuiz("energy", "bouncy", 0, 3)
        app.model.answerQuiz("cuddles", null, 1, 3)
        assertEquals(Screen.Quiz(2), app.ui.now.screen)
        app.model.answerQuiz("head_tilt", "yes", 2, 3)
        assertEquals("create Bruno FOREVER 2", app.core.log.single())
        assertEquals(Screen.Photo(Screen.Meeting), app.ui.now.screen)
    }

    /** F-01, rule 7: what the core says about playing by itself is what happens. */
    @Test
    fun theFirstMeetingWaitsForPlayUnlessTheCoreSaysOtherwise() {
        assertEquals(0, startsAtOpen(FirstMeetingPlan(false, listOf("wag"), "pet.first_meeting.forever")))
        assertEquals(1, startsAtOpen(FirstMeetingPlan(true, listOf("wag"), "pet.first_meeting.home")))
    }

    /** No storage in production yet: the person hears it gently and can carry on. */
    @Test
    fun aPhotoTheStudioCannotTakeIsRefusedGently() {
        val net = FakeTransport(200 to NO_ART, 503 to """{"error":{"code":"unavailable","message":"Later."}}""")
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.ui.go(Screen.Photo(Screen.Meeting))
        app.studio.usePhoto(Screen.Meeting) { ByteArray(3) }
        assertEquals(Note.Toned("app.photo.offline"), app.ui.now.note)
        assertEquals(Screen.Photo(Screen.Meeting), app.ui.now.screen)
        assertEquals(2, net.calls.size)
        assertFalse(app.ui.now.busy)
    }

    @Test
    fun aPhotoThatCannotBeReadIsNeverUploaded() {
        val net = FakeTransport()
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.usePhoto(Screen.Meeting) { null }
        assertTrue(net.calls.isEmpty())
        assertEquals(Note.Line(R.string.app_photo_unreadable), app.ui.now.note)
    }

    /** X-02: the account goes first, then the whole pet on this phone. */
    @Test
    fun deletingRemovesTheAccountAndThenEverythingHere() {
        val app = Setup(FakeTransport(200 to "{}"))
        app.settings.deleteEverything("a long password")
        assertEquals(listOf("erase"), app.core.log)
        assertEquals(listOf("hide", "cancel", "clear"), app.phone.log)
        assertNull(app.session.token)
        assertEquals(Screen.Welcome, app.ui.now.screen)
        assertEquals(Note.Line(R.string.account_deleted), app.ui.now.note)
    }

    @Test
    fun aWrongPasswordOrNoConnectionDeletesNothing() {
        val wrong = """{"error":{"code":"password_mismatch","message":"Nothing has been changed."}}"""
        val app = Setup(FakeTransport(403 to wrong))
        app.settings.deleteEverything("wrong")
        assertTrue(app.core.log.isEmpty())
        assertEquals("token", app.session.token)
        assertEquals(Note.Words("Nothing has been changed."), app.ui.now.note)
    }

    @Test
    fun whatIsLeftOnThePhoneIsRemovedOnTheNextTry() {
        val app = Setup(FakeTransport(200 to "{}"))
        app.core.eraseFails = true
        app.settings.deleteEverything("a long password")
        assertEquals(Screen.PhoneLeft, app.ui.now.screen)
        assertNull(backFrom(Screen.PhoneLeft))
        assertTrue(app.settings.onlyPhoneLeft)
        app.core.eraseFails = false
        app.model.start()
        assertEquals(Screen.Welcome, app.ui.now.screen)
        assertFalse(app.settings.onlyPhoneLeft)
    }

    /** F-33: a paused pet leaves the screen; a resting one may sleep on it. */
    @Test
    fun aPauseTakesThePetOffOtherApps() {
        val app = Setup(FakeTransport())
        app.settings.beginAway("rest", 1)
        assertEquals(listOf("clear"), app.phone.log)
        app.settings.beginAway("pause", null)
        assertEquals(listOf("clear", "clear", "hide"), app.phone.log)
        assertTrue(app.core.log.contains("away pause null"))
    }

    @Test
    fun thePetComesBackOverOtherAppsOnlyIfWantedAllowedAndNotPaused() {
        val app = Setup(FakeTransport())
        runBlocking { app.settings.resumeOverlay() }
        assertTrue(app.phone.log.isEmpty())
        app.core.saved = app.core.saved.copy(overlayOn = true)
        app.phone.mayDraw = false
        runBlocking { app.settings.resumeOverlay() }
        assertTrue(app.phone.log.isEmpty())
        app.phone.mayDraw = true
        runBlocking { app.settings.resumeOverlay() }
        assertEquals(listOf("show"), app.phone.log)
    }

    @Test
    fun theFirstScreenAndTheWayBack() {
        assertEquals(Screen.Welcome, firstScreen(null, signedIn = false))
        assertEquals(Screen.Mode, firstScreen(null, signedIn = true))
        assertEquals(Screen.Meeting, firstScreen(card(met = false), signedIn = true))
        assertEquals(Screen.Room, firstScreen(card(), signedIn = false))
        assertEquals(Screen.Settings, backFrom(Screen.Delete))
        assertEquals(Screen.Meeting, backFrom(Screen.Settings, settingsBack = Screen.Meeting))
        assertNull(backFrom(Screen.Room))
    }

    @Test
    fun theExportHoldsThePetAndSaysNothingOfAMissingAccount() {
        val out = ByteArrayOutputStream()
        assertTrue(runBlocking { writeExport(out, """{"pet":"Bruno"}""", null, null) { null } })
        val zip = ZipInputStream(ByteArrayInputStream(out.toByteArray()))
        assertEquals("pet.json", zip.nextEntry?.name)
        assertArrayEquals("""{"pet":"Bruno"}""".toByteArray(), zip.readBytes())
        assertNull(zip.nextEntry)
    }

    @Test
    fun bigPhotosAreReadSmaller() {
        assertEquals(1, sampleFor(1_000, 800, 1_536))
        assertEquals(2, sampleFor(4_000, 3_000, 1_536))
        assertEquals(4, sampleFor(8_000, 6_000, 1_536))
    }

    /** Rule 10: with no answer we cannot know, so the app does not claim to, either way. */
    @Test
    fun aDeletionWithNoAnswerIsNotCalledDoneOrFailed() {
        val app = Setup(Transport { throw IOException("timed out") })
        app.settings.deleteEverything("a long password")
        assertEquals(Note.Line(R.string.app_delete_unsure), app.ui.now.note)
        assertTrue(app.core.log.isEmpty())
    }

    /** Rule 10: no password, account or connection is needed to remove the pet from this phone. */
    @Test
    fun thePhoneCanBeClearedWithoutAnAccount() {
        val net = FakeTransport()
        val app = Setup(net, session = FakeSession(token = null))
        app.settings.removeFromPhone()
        assertTrue(net.calls.isEmpty())
        assertEquals(listOf("erase"), app.core.log)
        assertEquals(Screen.Welcome, app.ui.now.screen)
        assertEquals(Note.Line(R.string.app_remove_here_done), app.ui.now.note)
    }

    /** Rule 10: the way out is open before the first meeting, and with no pet at all. */
    @Test
    fun settingsOpenWithoutAPetAndGoBackWhereTheyCameFrom() {
        val app = Setup(FakeTransport(), core = FakeCore(card = null))
        app.settings.open(Screen.Mode)
        assertEquals(Screen.Settings, app.ui.now.screen)
        assertEquals(Screen.Mode, backFrom(app.ui.now.screen, app.ui.now.settingsBack))
    }

    @Test
    fun theFirstMeetingIsReadyEvenWhileSomethingElseIsRunning() {
        val app = Setup(FakeTransport())
        app.ui.run { awaitCancellation() }
        assertTrue(app.ui.now.busy)
        runBlocking { app.model.prepareMeeting() }
        assertEquals(listOf("wag"), app.ui.now.meeting?.moves)
    }

    /** F-33: turning the pet on in settings does not end a pause. */
    @Test
    fun aPausedPetStaysAwayWhenTheOverlayIsTurnedOn() {
        val app = Setup(FakeTransport())
        app.settings.beginAway("pause", null)
        app.settings.setOverlay(true)
        assertTrue(app.core.saved.overlayOn)
        assertFalse(app.phone.log.contains("show"))
    }

    /** Rule 11: the parent may take days, and the app may close meanwhile. */
    @Test
    fun aSignUpWaitingForAParentSurvivesARestart() {
        val session = FakeSession(token = null)
        val answers = FakeTransport(age(needsParent = true, open = true), 200 to """{"request_id":"r","claim_secret":"s"}""")
        val app = Setup(answers, session = session)
        app.account.checkAge("2012-04-01")
        app.account.askParent("parent@example.com")
        val later = Setup(FakeTransport(201 to """{"token":"t"}"""), core = FakeCore(card = null), session = session)
        later.model.start()
        assertEquals(Screen.Parent, later.ui.now.screen)
        assertEquals("2012-04-01", later.ui.now.draft.birthDate)
        assertEquals(ConsentClaim("r", "s"), later.ui.now.draft.consent)
        later.account.signUp("me@example.com", "a long password")
        assertNull(session.waitingConsent)
    }

    /** The answer was lost, but a painting may have started: its photo must stay, or it cannot be painted. */
    @Test
    fun aPhotoStaysWhenAPaintingMayHaveStarted() {
        val net = FakeTransport(200 to NO_ART, 201 to """{"photo_id":"p9"}""", 503 to "")
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.usePhoto(Screen.Room) { ByteArray(3) }
        assertFalse(net.calls.any { it.method == "DELETE" })
        assertEquals(Note.Toned("app.photo.offline"), app.ui.now.note)
    }

    @Test
    fun aPaintingTheStudioAlreadyHasIsPickedUpInsteadOfASecondPhoto() {
        val job = """{"job_id":"j1","status":"queued","message":"m","can_retry":false}"""
        val net = FakeTransport(200 to account, 200 to job)
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.usePhoto(Screen.Room) { ByteArray(3) }
        assertEquals(listOf("GET", "GET"), net.calls.map { it.method })
        assertTrue(app.core.log.contains("painting j1"))
        assertEquals(Screen.Painting(Screen.Room), app.ui.now.screen)
    }

    @Test
    fun aUsedFirstPaintingIsSaidBeforeAnyPhotoIsSent() {
        val used = """{"data":{"pet_studio":{"painting_usage":[{"pet_id":"${card().id}","kind":"first_painting"}]}}}"""
        val net = FakeTransport(200 to used)
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.usePhoto(Screen.Room) { ByteArray(3) }
        assertEquals(1, net.calls.size)
        assertEquals(Note.Line(R.string.app_art_used), app.ui.now.note)
    }

    /** X-02: a picture that arrives after the person deleted it is dropped. */
    @Test
    fun aDeletedPaintingDoesNotComeBack() {
        val done =
            """{"job_id":"j1","status":"done","template":"dog_medium","art_url":"https://a.example/j1","message":"m","can_retry":false}"""
        val core = FakeCore(card().copy(paintingJobId = "j1"))
        var asked = 0
        val net =
            Transport {
                asked += 1
                // The painting is deleted while its picture is on the way.
                if (asked == 2) core.card = card()
                HttpAnswer(200, (if (asked == 1) done else "picture").toByteArray())
            }
        val app = Setup(net, core = core)
        runBlocking {
            app.pets.refresh()
            app.studio.lookQuietly()
        }
        assertEquals(2, asked)
        assertFalse(core.log.any { it.startsWith("painting ready") })
    }

    /** The studio took the repaint but its answer was lost: the next try finds it. */
    @Test
    fun aRepaintWhoseAnswerWasLostIsFound() {
        val list = """[{"id":"j1","pet_id":"p"},{"id":"j2","pet_id":"p","parent_job_id":"j1","status":"queued"}]"""
        val job = """{"job_id":"j2","status":"queued","message":"m","can_retry":false}"""
        val no = """{"error":{"code":"already_answered","message":"On its way."}}"""
        val app = Setup(FakeTransport(409 to no, 200 to """{"data":{"pet_studio":{"paintings":$list}}}""", 200 to job))
        app.ui.change { it.copy(painting = PaintingJob("j1", "done", null, null, "m", null, false)) }
        app.studio.repaint(mapOf("ears" to "floppy"))
        assertTrue(app.core.log.contains("painting j2"))
        assertEquals("j2", app.ui.now.painting?.id)
    }

    @Test
    fun aPhotoLeftByAnEarlierTryIsReplaced() {
        val left = """{"data":{"pet_studio":{"photos":[{"id":"p1","pet_id":"${card().id}"}]}}}"""
        val net = FakeTransport(200 to left, 204 to "", 503 to "")
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.usePhoto(Screen.Room) { ByteArray(3) }
        assertEquals(listOf("GET", "DELETE", "POST"), net.calls.map { it.method })
    }

    private val account =
        """{"data":{"pet_studio":{"photos":[{"id":"p1","pet_id":"${card().id}","download_link":"https://a.example/p1"}],""" +
            """"paintings":[{"id":"j1","pet_id":"${card().id}","art_download_link":"https://a.example/j1"},""" +
            """{"id":"j2","pet_id":"another","art_download_link":null}],"likeness_checks":[]}}}"""

    /** X-02: the photos themselves are in the file, and a missing one is never called complete. */
    @Test
    fun theExportHoldsEveryPhotoAndPaintingOrSaysSo() {
        val out = ByteArrayOutputStream()
        val whole = Setup(FakeTransport(200 to account, 200 to "photo", 200 to "painting"))
        whole.settings.export { out }
        assertEquals(Note.Line(R.string.app_export_saved), whole.ui.now.note)
        val zip = ZipInputStream(ByteArrayInputStream(out.toByteArray()))
        val names = generateSequence { zip.nextEntry?.name }.toList()
        assertEquals(listOf("pet.json", "account.json", "photos/p1.png", "paintings/j1.png"), names)
        val partly = Setup(FakeTransport(200 to account, 403 to "", 200 to "painting"))
        partly.settings.export { ByteArrayOutputStream() }
        assertEquals(Note.Line(R.string.app_export_partial), partly.ui.now.note)
    }

    /** The privacy line says photos can be deleted at any time: only this pet's, then the phone's copy. */
    @Test
    fun deletingTheArtDeletesItOnOurSideFirst() {
        val net = FakeTransport(200 to account, 204 to "", 404 to "")
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.deleteArt(Screen.Room)
        val asked = net.calls.drop(1).map { "${it.method} ${it.url.substringAfter("/v1/studio/")}" }
        assertEquals(listOf("DELETE photos/p1", "DELETE jobs/j1"), asked)
        assertTrue(app.core.log.contains("painting removed"))
        val stuck = Setup(FakeTransport(200 to account, 503 to ""))
        runBlocking { stuck.pets.refresh() }
        stuck.studio.deleteArt(Screen.Room)
        assertFalse(stuck.core.log.contains("painting removed"))
    }

    /** F-03: a finished painting that did not arrive is fetched again, not shown as finished. */
    @Test
    fun aPaintingThatDidNotArriveIsNotCalledSaved() {
        val done =
            """{"job_id":"j1","status":"done","template":"dog_medium","art_url":"https://a.example/j1","message":"m","can_retry":false}"""
        val core = FakeCore(card().copy(paintingJobId = "j1"))
        val app = Setup(FakeTransport(200 to done, 500 to ""), core = core)
        runBlocking { app.pets.refresh() }
        app.studio.check()
        assertEquals("done", app.ui.now.painting?.status)
        assertFalse(hasPainting(app.pets.card.value, "j1"))
        assertEquals(Note.Line(R.string.error_unavailable), app.ui.now.note)
    }

    @Test
    fun aPhotoThatLedToNoPaintingIsNotKeptOnOurSide() {
        val no = """{"error":{"code":"first_painting_made","message":"Already painted."}}"""
        val net = FakeTransport(200 to NO_ART, 201 to """{"photo_id":"p9"}""", 409 to no, 204 to "")
        val app = Setup(net)
        runBlocking { app.pets.refresh() }
        app.studio.usePhoto(Screen.Room) { ByteArray(3) }
        assertEquals("https://api.example/v1/studio/photos/p9", net.calls.last().url)
        assertEquals("DELETE", net.calls.last().method)
        assertEquals(Note.Words("Already painted."), app.ui.now.note)
    }

    private companion object {
        const val NO_ART = """{"data":{}}"""
    }
}
