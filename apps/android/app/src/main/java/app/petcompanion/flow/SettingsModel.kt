package app.petcompanion.flow

import app.petcompanion.R
import app.petcompanion.core.CareSettings
import app.petcompanion.core.PetException
import app.petcompanion.net.PetApi
import app.petcompanion.net.Reply
import app.petcompanion.pet.PetHost
import app.petcompanion.session.SessionStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Settings, and leaving: rest, pause, export and delete, free and simple (rule 10, X-02, F-33). */
class SettingsModel(
    private val ui: UiStore,
    private val api: PetApi,
    private val pets: PetHost,
    private val session: SessionStore,
    private val phone: Phone,
) {
    /** Reads the settings and opens their screen. */
    fun open() {
        ui.run {
            guarded {
                val now = pets.ask { core, _ -> core.settings() }
                ui.change { it.copy(settings = now) }
                ui.go(Screen.Settings)
            }
        }
    }

    /** Saves one change at once. */
    fun save(changed: CareSettings) {
        ui.run {
            guarded {
                pets.ask { core, _ -> core.saveSettings(changed) }
                ui.change { it.copy(settings = changed) }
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
                if (on) phone.showOverlay() else phone.hideOverlay()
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

    /** Writes everything we keep into one file the person chose (X-02). */
    fun export(open: () -> OutputStream?) {
        ui.run {
            try {
                val memories = pets.ask { core, _ -> core.exportMemories() }
                val account = (api.exportAccount() as? Reply.Ok)?.value
                val painting = pets.card.value?.artPath?.let(::File)
                withContext(Dispatchers.IO) {
                    val out = open() ?: throw IOException("no file to write to")
                    out.use { writeExport(it, memories, account, painting) }
                }
                ui.say(Note.Line(if (account == null) R.string.app_export_phone_only else R.string.app_export_saved))
            } catch (_: PetException) {
                ui.say(Note.Line(R.string.app_export_failed))
            } catch (_: IOException) {
                ui.say(Note.Line(R.string.app_export_failed))
            } catch (_: SecurityException) {
                ui.say(Note.Line(R.string.app_export_failed))
            }
        }
    }

    /**
     * Deletes everything for good, after the person read that it can't be undone and typed their
     * password. The account goes first: if the backend cannot be reached or says no, nothing is
     * deleted anywhere and the screen says so.
     */
    fun deleteEverything(password: String) {
        ui.run {
            when (val reply = api.deleteAccount(password)) {
                is Reply.Ok -> {
                    session.eraseDue = true
                    finishErasing()
                }

                is Reply.Refused -> {
                    ui.explain(reply)
                }

                is Reply.Offline -> {
                    ui.say(Note.Line(R.string.app_delete_failed))
                }
            }
        }
    }

    /** Tries again to remove what is left on this phone after the account was deleted. */
    fun retryErasing() {
        ui.run { finishErasing() }
    }

    /** Removes the pet, the whole database file and the paintings from this phone. */
    suspend fun finishErasing() {
        phone.hideOverlay()
        phone.cancelReminders()
        try {
            pets.eraseEverything()
            session.clear()
            ui.change { Ui(screen = Screen.Welcome, busy = it.busy, note = Note.Line(R.string.account_deleted)) }
        } catch (_: PetException) {
            // eraseDue stays set, so this is also tried the next time the app opens.
            ui.go(Screen.Delete)
            ui.say(Note.Line(R.string.app_delete_phone_left))
        }
    }

    /** Whether only this phone's files are left to remove. */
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

/** One ZIP with the pet's memories, the account's data if we could get it, and the painting. */
fun writeExport(
    out: OutputStream,
    memories: String,
    account: ByteArray?,
    painting: File?,
) {
    val zip = ZipOutputStream(out)
    zip.putNextEntry(ZipEntry("pet.json"))
    zip.write(memories.toByteArray())
    zip.closeEntry()
    if (account != null) {
        zip.putNextEntry(ZipEntry("account.json"))
        zip.write(account)
        zip.closeEntry()
    }
    if (painting?.isFile == true) {
        zip.putNextEntry(ZipEntry("painting.${imageEnding(painting)}"))
        painting.inputStream().use { it.copyTo(zip) }
        zip.closeEntry()
    }
    zip.finish()
}

/** The file ending for an image, read from its first bytes. */
fun imageEnding(image: File): String {
    val start = image.inputStream().use { stream -> ByteArray(4).also { stream.read(it) } }
    return when {
        start[0] == 0xFF.toByte() -> "jpg"
        String(start, Charsets.ISO_8859_1) == "RIFF" -> "webp"
        else -> "png"
    }
}
