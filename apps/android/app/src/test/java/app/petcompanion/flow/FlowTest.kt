package app.petcompanion.flow

import app.petcompanion.FakeCore
import app.petcompanion.FakePhone
import app.petcompanion.FakeSession
import app.petcompanion.FakeTransport
import app.petcompanion.R
import app.petcompanion.card
import app.petcompanion.core.FirstMeetingPlan
import app.petcompanion.core.PetMode
import app.petcompanion.net.PetApi
import app.petcompanion.pet.PetHost
import app.petcompanion.pet.momentOf
import app.petcompanion.ui.startsAtOpen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.time.LocalDate
import java.util.zip.ZipInputStream

class FlowTest {
    /** The screens' logic with everything around it faked. Work runs at once. */
    private class Setup(
        net: FakeTransport,
        val core: FakeCore = FakeCore(),
        val session: FakeSession = FakeSession(),
        val phone: FakePhone = FakePhone(),
    ) {
        val ui = UiStore(CoroutineScope(Dispatchers.Unconfined))
        val pets = PetHost({ core }, { momentOf(0L, 0, false) }, Dispatchers.Unconfined)
        private val api = PetApi("https://api.example", net, { session.token }, Dispatchers.Unconfined)
        val account = AccountModel(ui, api, session)
        val studio = StudioModel(ui, api, pets)
        val settings = SettingsModel(ui, api, pets, session, phone)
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
        val app = Setup(FakeTransport(503 to """{"error":{"code":"unavailable","message":"Later."}}"""))
        runBlocking { app.pets.refresh() }
        app.ui.go(Screen.Photo(Screen.Meeting))
        app.studio.usePhoto(Screen.Meeting) { ByteArray(3) }
        assertEquals(Note.Toned("app.photo.offline"), app.ui.now.note)
        assertEquals(Screen.Photo(Screen.Meeting), app.ui.now.screen)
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
        assertEquals(listOf("hide", "cancel"), app.phone.log)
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
        assertEquals(Note.Line(R.string.app_delete_phone_left), app.ui.now.note)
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
        assertTrue(app.phone.log.isEmpty())
        app.settings.beginAway("pause", null)
        assertEquals(listOf("hide"), app.phone.log)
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
        assertNull(backFrom(Screen.Room))
    }

    @Test
    fun theExportHoldsThePetAndSaysNothingOfAMissingAccount() {
        val out = ByteArrayOutputStream()
        writeExport(out, """{"pet":"Bruno"}""", null, null)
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
}
