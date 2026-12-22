package app.petcompanion

import android.content.Context
import app.petcompanion.anim.PetAnimators
import app.petcompanion.anim.PlaceholderPetView
import app.petcompanion.core.PetCore
import app.petcompanion.core.eraseDataDir
import app.petcompanion.flow.AccountModel
import app.petcompanion.flow.AppModel
import app.petcompanion.flow.Phone
import app.petcompanion.flow.SettingsModel
import app.petcompanion.flow.StudioModel
import app.petcompanion.flow.UiStore
import app.petcompanion.net.HttpsTransport
import app.petcompanion.net.PetApi
import app.petcompanion.pet.PetHost
import app.petcompanion.pet.PetTouchFeel
import app.petcompanion.pet.phoneMoment
import app.petcompanion.reminders.ReminderScheduler
import app.petcompanion.session.KeystoreSessionStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import java.io.File
import java.io.IOException

/** Builds the app's objects once and connects them. */
@OptIn(ExperimentalCoroutinesApi::class)
class AppGraph(
    private val app: Context,
) {
    /** Work that outlives a screen. */
    val scope = MainScope()

    /** True while this app is in front: the pet is then in its room, not over other apps. */
    val roomVisible = MutableStateFlow(false)

    /** The Rust core, one call at a time. */
    val pets =
        PetHost(
            open = { now -> PetCore.open(File(app.filesDir, "pet").path, now) },
            clock = { phoneMoment(app) },
            worker = Dispatchers.IO.limitedParallelism(1),
            eraseFiles = { eraseDataDir(File(app.filesDir, "pet").path) },
        )

    /** Soft vibrations. */
    val touchFeel = PetTouchFeel(app)

    /** The next reminder's alarm. */
    val reminders = ReminderScheduler(app, pets)

    private val session = KeystoreSessionStore(app)
    private val api = PetApi(BuildConfig.API_BASE_URL, HttpsTransport(), { session.token })
    private val phone: Phone = AndroidPhone(app, reminders)

    /** What every screen shows. */
    val ui = UiStore(scope)

    /** Sign-up, sign-in and the age gate. */
    val account = AccountModel(ui, api, session)

    /** The photo and the painting. */
    val studio = StudioModel(ui, api, pets)

    /** Settings, rest, export and deletion. */
    val settings = SettingsModel(ui, api, pets, session, phone)

    /** Moving between screens. */
    val model = AppModel(ui, pets, session, phone, settings) { scope.launch { studio.lookQuietly() } }

    /** An animator for a body template. [context] is a screen's or a window's own context. */
    fun animators(context: Context) =
        PetAnimators(
            hasAsset = { path -> hasAsset(path) },
            placeholder = { PlaceholderPetView(context) },
        )

    private fun hasAsset(path: String): Boolean =
        try {
            app.assets.open(path).close()
            true
        } catch (_: IOException) {
            false
        }
}
