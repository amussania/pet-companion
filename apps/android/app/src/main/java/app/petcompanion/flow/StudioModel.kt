package app.petcompanion.flow

import app.petcompanion.R
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetException
import app.petcompanion.net.PaintingJob
import app.petcompanion.net.PetApi
import app.petcompanion.net.Reply
import app.petcompanion.pet.PetHost
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.io.File
import java.io.IOException

/** The tweak choices the studio accepts (F-03), in the order to show them. */
val TWEAKS: Map<String, List<String>> =
    mapOf(
        "coat_colour" to
            listOf("black", "white", "brown", "golden", "cream", "grey", "ginger", "tan", "black_and_white", "tricolour", "brindle"),
        "eye_colour" to listOf("brown", "amber", "hazel", "green", "blue", "two_colours"),
        "markings" to
            listOf(
                "plain",
                "white_chest",
                "white_paws",
                "face_mask",
                "spots",
                "patches",
                "stripes",
                "more_markings",
                "fewer_markings",
            ),
        "ears" to listOf("upright", "floppy", "half_folded", "one_up_one_down"),
        "body" to listOf("small", "medium", "large"),
    )

/** The photo and the painting. Every refusal is gentle: the pet can always move in without them. */
class StudioModel(
    private val ui: UiStore,
    private val api: PetApi,
    private val pets: PetHost,
) {
    private val oneAtATime = Mutex()

    /** Uploads the photo the person picked, read by [read], and starts the painting. */
    fun usePhoto(
        then: Screen,
        read: suspend () -> ByteArray?,
    ) {
        ui.run {
            val jpeg = read()
            if (jpeg == null) {
                ui.say(Note.Line(R.string.app_photo_unreadable))
            } else {
                paint(jpeg, then)
            }
        }
    }

    private suspend fun paint(
        jpeg: ByteArray,
        then: Screen,
    ) {
        val card = pets.card.value ?: return
        // An earlier try may have reached the studio although its answer never reached this phone.
        // Then that painting is picked up, and no photo is sent only to be refused.
        val account = api.exportAccount()
        if (account !is Reply.Ok) return refused(account)
        if (pickUp(card, account.value, then)) return
        if (firstPaintingUsed(account.value, card.id)) return ui.say(Note.Line(R.string.app_art_used))
        // Photos an earlier try left behind, which no painting ever used.
        for (left in artOf(account.value).orEmpty().filter { it.isPhoto && it.petId == card.id }) api.deletePhoto(left.id)
        val uploaded = api.uploadPhoto(card.id, card.modeCode, jpeg)
        if (uploaded !is Reply.Ok) return refused(uploaded)
        val started = api.startPainting(card.id, uploaded.value, card.modeCode, card.species, ui.now.draft.size)
        if (started !is Reply.Ok) {
            // A clear no means no painting came of it, so the photo does not stay on our side either.
            // Anything else may have started one, which needs its photo: the next try finds it.
            if (started is Reply.Refused && started.status in 400..499) api.deletePhoto(uploaded.value)
            return refused(started)
        }
        if (!remember(started.value)) return
        ui.go(Screen.Painting(then))
        look(started.value)
    }

    /** Goes on with a painting the studio already has for this pet. False if there is none. */
    private suspend fun pickUp(
        card: PetCard,
        account: ByteArray,
        then: Screen,
    ): Boolean {
        val job = artOf(account).orEmpty().firstOrNull { !it.isPhoto && it.petId == card.id } ?: return false
        if (!remember(job.id)) return true
        ui.go(Screen.Painting(then))
        look(job.id)
        return true
    }

    /** No storage or painter in this deployment, or no connection: say it kindly, and carry on. */
    private fun refused(reply: Reply<*>) {
        val away = reply is Reply.Offline || (reply is Reply.Refused && reply.status >= 500)
        if (away) ui.say(Note.Toned("app.photo.offline")) else ui.explain(reply)
    }

    /** Looks at how the painting is getting on. */
    fun check() {
        val job = pets.card.value?.paintingJobId ?: return
        ui.run { look(job) }
    }

    private suspend fun look(jobId: String) {
        val reply = api.painting(jobId)
        if (reply !is Reply.Ok) {
            ui.explain(reply)
            return
        }
        ui.change { it.copy(painting = reply.value) }
        if (reply.value.status == "done") bringHome(reply.value)?.let(ui::say)
    }

    /** Looks once without a word, so a painting that finished meanwhile reaches the pet. */
    suspend fun lookQuietly() {
        val card = pets.card.value ?: return
        val job = card.paintingJobId ?: return
        if (hasPainting(card, job)) return
        val reply = api.painting(job)
        if (reply is Reply.Ok && reply.value.status == "done") bringHome(reply.value)
    }

    /**
     * Saves a finished painting on the phone and tells the core which body it is for. Returns what
     * to say if that did not work; the next look tries again.
     */
    private suspend fun bringHome(job: PaintingJob): Note? = oneAtATime.withLock { saveArt(job) }

    private suspend fun saveArt(job: PaintingJob): Note? {
        val unavailable = Note.Line(R.string.error_unavailable)
        val template = job.template ?: return unavailable
        val url = job.artUrl ?: return unavailable
        val file = artFile(job.id)
        if (!wanted(pets.card.value, job.id) || hasPainting(pets.card.value, job.id)) return null
        val art = api.download(url)
        if (art !is Reply.Ok) return noteFor(art)
        return try {
            // The person may have deleted the painting or everything while it was on its way. Then
            // it is dropped, and a core that was erased is not opened again for it.
            if (wanted(pets.card.value, job.id)) {
                pets.ask { core, now ->
                    if (wanted(core.pet(now), job.id)) {
                        writeWhole(File(core.artDir(), file), art.value)
                        core.paintingReady(template, file)
                    }
                }
                pets.refresh()
            }
            null
        } catch (_: PetException) {
            Note.Line(R.string.app_error_storage)
        } catch (_: IOException) {
            Note.Line(R.string.app_error_storage)
        }
    }

    /** "Does this look like them?" Yes. */
    fun looksRight(then: Screen) {
        val job = ui.now.painting ?: return
        ui.run {
            val reply = api.looksRight(job.id)
            if (reply is Reply.Ok) ui.go(then) else ui.explain(reply)
        }
    }

    /** Keeps this painting and saves the fixes with it: free, and never used up (F-03 grief note). */
    fun saveFixes(fixes: Map<String, String>) {
        val job = ui.now.painting ?: return
        ui.run {
            val reply = api.adjust(job.id, fixes)
            if (reply is Reply.Ok) ui.say(Note.Toned("app.painting.fixes_saved")) else ui.explain(reply)
        }
    }

    /**
     * Deletes this pet's photos and paintings, on our side and then on this phone. It stops at the
     * first that could not be deleted and says so; trying again carries on from there.
     */
    fun deleteArt(then: Screen) {
        val card = pets.card.value ?: return
        ui.run {
            val failed = deleteOnOurSide(card.id)
            if (failed != null) {
                ui.explain(failed)
                return@run
            }
            try {
                // A picture still on its way finds out here that nobody wants it any more.
                pets.ask { core, _ -> core.paintingRemoved() }
                pets.refresh()
                ui.change { it.copy(painting = null) }
                ui.go(then)
                ui.say(Note.Line(R.string.app_art_deleted))
            } catch (_: PetException) {
                ui.say(Note.Line(R.string.app_error_storage))
            }
        }
    }

    /** Null when nothing of this pet's art is left there, or the answer that stopped it. */
    private suspend fun deleteOnOurSide(petId: String): Reply<*>? {
        val account = api.exportAccount()
        if (account !is Reply.Ok) return account
        val art = artOf(account.value) ?: return Reply.Offline
        for (item in art.filter { it.petId == petId }) {
            val reply = if (item.isPhoto) api.deletePhoto(item.id) else api.deletePainting(item.id)
            val gone = reply is Reply.Ok || (reply is Reply.Refused && reply.status == 404)
            if (!gone) return reply
        }
        return null
    }

    /** Paints again with the person's fixes. */
    fun repaint(tweaks: Map<String, String>) {
        val job = ui.now.painting ?: return
        ui.run {
            val reply = api.repaint(job.id, tweaks)
            val next = if (reply is Reply.Ok) reply.value else startedAnyway(job.id, reply)
            if (next == null) {
                ui.explain(reply)
            } else if (remember(next)) {
                // Not the old painting any more, even if the first look at the new one fails.
                ui.change { it.copy(painting = null) }
                look(next)
            }
        }
    }

    /** The repaint of [jobId] the studio has although its answer never reached this phone, if any. */
    private suspend fun startedAnyway(
        jobId: String,
        reply: Reply<*>,
    ): String? {
        val clearNo = reply is Reply.Refused && reply.status < 500 && reply.code != "already_answered"
        if (clearNo) return null
        val account = api.exportAccount()
        if (account !is Reply.Ok) return null
        return artOf(account.value).orEmpty().firstOrNull { it.parentId == jobId && !it.failed }?.id
    }

    /** Tries a painting that did not work again. */
    fun retry() {
        val job = ui.now.painting ?: return
        ui.run {
            val reply = api.retry(job.id)
            if (reply is Reply.Ok) {
                ui.change { it.copy(painting = null) }
                look(job.id)
            } else {
                ui.explain(reply)
            }
        }
    }

    /** False, with a note, if this phone could not save it. The next try finds the painting again. */
    private suspend fun remember(jobId: String): Boolean =
        try {
            pets.ask { core, _ -> core.paintingStarted(jobId) }
            pets.refresh()
            true
        } catch (_: PetException) {
            ui.say(Note.Line(R.string.app_error_storage))
            false
        }
}

/** The file a job's painting is saved in. */
private fun artFile(jobId: String): String = "$jobId.img"

/** Whether the painting of job [jobId] is saved on this phone. */
fun hasPainting(
    card: PetCard?,
    jobId: String,
): Boolean = card?.artPath?.endsWith(artFile(jobId)) == true

/** Whether the pet is still waiting for the painting of job [jobId]. */
private fun wanted(
    card: PetCard?,
    jobId: String,
): Boolean = card?.paintingJobId == jobId

/** Writes a file whole or not at all. */
fun writeWhole(
    file: File,
    bytes: ByteArray,
) {
    file.parentFile?.mkdirs()
    val part = File(file.path + ".part")
    part.writeBytes(bytes)
    if (!part.renameTo(file)) {
        part.delete()
        throw IOException("could not save the painting")
    }
}
