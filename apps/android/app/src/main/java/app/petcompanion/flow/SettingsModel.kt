package app.petcompanion.flow

import androidx.annotation.StringRes
import app.petcompanion.R
import app.petcompanion.core.CareSettings
import app.petcompanion.core.PetException
import app.petcompanion.net.PetApi
import app.petcompanion.net.Reply
import app.petcompanion.pet.PetHost
import app.petcompanion.session.SessionStore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.io.OutputStream

/** Settings, and leaving: rest, pause, export and delete, free and simple (rule 10, X-02, F-33). */
class SettingsModel(
    private val ui: UiStore,
    private val api: PetApi,
    private val pets: PetHost,
    private val session: SessionStore,
    private val phone: Phone,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    /**
     * Opens settings from any screen. Even if the pet cannot be read, export and deletion are
     * there (rule 10).
     */
    fun open(from: Screen = Screen.Room) {
        ui.run {
            val now =
                try {
                    pets.ask { core, _ -> core.settings() }
                } catch (_: PetException) {
                    null
                }
            ui.change { it.copy(settings = now, settingsBack = from, signedIn = session.token != null) }
            ui.go(Screen.Settings)
        }
    }

    /** Saves one change at once. */
    fun save(changed: CareSettings) {
        ui.run {
            guarded {
                pets.ask { core, _ -> core.saveSettings(changed) }
                ui.change { it.copy(settings = changed) }
                pets.refresh()
                phone.planReminders()
            }
        }
    }

    /** Turns the pet over other apps on or off. Android's own permission comes first. */
    fun setOverlay(on: Boolean) {
        ui.run {
            guarded {
                val changed = pets.ask { core, _ -> core.settings() }.copy(overlayOn = on)
                pets.ask { core, _ -> core.saveSettings(changed) }
                ui.change { it.copy(settings = changed) }
                // Not while visits are paused: the pet then comes back when the pause ends (F-33).
                if (on) resumeOverlay() else phone.hideOverlay()
            }
        }
    }

    /** Lets the pet rest or pauses visits (F-33). Nothing changes until it ends. */
    fun beginAway(
        kind: String,
        days: Int?,
    ) {
        ui.run {
            guarded {
                pets.beginAway(kind, days)
                phone.clearReminder()
                // A paused pet is not on the screen, so its window and its notice go too.
                if (kind == PAUSE) phone.hideOverlay()
                ui.go(Screen.Room)
            }
        }
    }

    /** Ends a rest or a pause. */
    fun endAway() {
        ui.run {
            guarded {
                pets.endAway()
                resumeOverlay()
                phone.planReminders()
            }
        }
    }

    /** Puts the pet back over other apps if the person wants that and Android allows it. */
    suspend fun resumeOverlay() {
        val wanted = pets.ask { core, _ -> core.settings() }.overlayOn
        val paused = pets.card.value?.away?.kind == PAUSE
        if (wanted && !paused && phone.canDrawOverApps()) phone.showOverlay()
    }

    /** The person sent the pet home from another app. */
    suspend fun sentHome() {
        guarded {
            val changed = pets.ask { core, _ -> core.settings() }.copy(overlayOn = false)
            pets.ask { core, _ -> core.saveSettings(changed) }
            ui.change { it.copy(settings = changed) }
        }
    }

    /** Signs out here. The pet stays on this phone. */
    fun signOut() {
        ui.run {
            api.signOut()
            session.clear()
            ui.change { it.copy(signedIn = false) }
        }
    }

    /**
     * Writes everything we keep into one file the person chose (X-02), photos and paintings
     * included: links to them would stop working. The note says plainly if something is missing.
     */
    fun export(open: () -> OutputStream?) {
        ui.run { ui.say(Note.Line(exportTo(open))) }
    }

    private suspend fun exportTo(open: () -> OutputStream?): Int {
        var unreadable = false
        val memories =
            try {
                pets.ask { core, _ -> core.exportMemories() }
            } catch (_: PetException.NoPet) {
                null
            } catch (_: PetException) {
                unreadable = true
                null
            }
        val account = (api.exportAccount() as? Reply.Ok)?.value
        if (memories == null && account == null) return R.string.app_export_failed
        val painting = pets.card.value?.artPath?.let(::File)
        return try {
            val whole =
                withContext(io) {
                    val out = open() ?: throw IOException("no file to write to")
                    out.use { stream ->
                        writeExport(stream, memories, account, painting) { url -> (api.download(url) as? Reply.Ok)?.value }
                    }
                }
            when {
                account == null -> R.string.app_export_phone_only
                unreadable || !whole -> R.string.app_export_partial
                else -> R.string.app_export_saved
            }
        } catch (_: IOException) {
            R.string.app_export_failed
        } catch (_: SecurityException) {
            R.string.app_export_failed
        }
    }

    /**
     * Deletes everything for good, after the person read that it can't be undone and typed their
     * password. The account goes first. If the backend says no, nothing is deleted anywhere. If no
     * answer came back, we cannot know, and the screen says that too.
     */
    fun deleteEverything(password: String) {
        ui.run {
            when (val reply = api.deleteAccount(password)) {
                is Reply.Ok -> {
                    session.eraseDue = true
                    finishErasing(R.string.account_deleted)
                }

                is Reply.Refused -> {
                    ui.explain(reply)
                }

                is Reply.Offline -> {
                    ui.say(Note.Line(R.string.app_delete_unsure))
                }
            }
        }
    }

    /**
     * Removes the pet from this phone only, with no password and no connection needed: for someone
     * who cannot sign in, or whose account is already gone (rule 10).
     */
    fun removeFromPhone() {
        ui.run {
            if (session.token != null) api.signOut()
            session.eraseDue = true
            finishErasing()
        }
    }

    /** Tries again to remove what is left on this phone. */
    fun retryErasing() {
        ui.run { finishErasing() }
    }

    /** Removes the pet, the whole database file and the paintings from this phone, then says [done]. */
    suspend fun finishErasing(
        @StringRes done: Int = R.string.app_remove_here_done,
    ) {
        phone.hideOverlay()
        phone.cancelReminders()
        phone.clearReminder()
        try {
            pets.eraseEverything()
            session.clear()
            ui.change { Ui(screen = Screen.Welcome, busy = it.busy, note = Note.Line(done)) }
        } catch (_: PetException) {
            // eraseDue stays set, so this is also tried the next time the app opens.
            ui.go(Screen.PhoneLeft)
        }
    }

    /** Whether everything is to be removed but some of this phone's files are still here. */
    val onlyPhoneLeft: Boolean get() = session.eraseDue

    private suspend fun guarded(work: suspend () -> Unit) {
        try {
            work()
        } catch (_: PetException) {
            ui.say(Note.Line(R.string.app_error_storage))
        }
    }

    private companion object {
        const val PAUSE = "pause"
    }
}
