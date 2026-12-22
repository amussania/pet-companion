package app.petcompanion.flow

import app.petcompanion.R
import app.petcompanion.core.PetException
import app.petcompanion.net.PaintingJob
import app.petcompanion.net.PetApi
import app.petcompanion.net.Reply
import app.petcompanion.pet.PetHost
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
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
        val uploaded = api.uploadPhoto(card.id, card.modeCode, jpeg)
        if (uploaded !is Reply.Ok) return refused(uploaded)
        val started = api.startPainting(card.id, uploaded.value, card.modeCode, card.species, ui.now.draft.size)
        if (started !is Reply.Ok) return refused(started)
        remember(started.value)
        ui.go(Screen.Painting(then))
        look(started.value)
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
        if (reply.value.status == "done") bringHome(reply.value)
    }

    /** Saves a finished painting on the phone and tells the core which body it is for. */
    private suspend fun bringHome(job: PaintingJob) {
        val template = job.template ?: return
        val url = job.artUrl ?: return
        val file = "${job.id}.img"
        val saved = pets.card.value?.artPath
        if (saved?.endsWith(file) == true) return
        val art = api.download(url)
        if (art !is Reply.Ok) {
            ui.explain(art)
            return
        }
        try {
            val folder = pets.ask { core, _ -> core.artDir() }
            withContext(Dispatchers.IO) { writeWhole(File(folder, file), art.value) }
            pets.ask { core, _ -> core.paintingReady(template, file) }
            pets.refresh()
        } catch (_: PetException) {
            ui.say(Note.Line(R.string.app_error_storage))
        } catch (_: IOException) {
            ui.say(Note.Line(R.string.app_error_storage))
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

    /** Paints again with the person's fixes. */
    fun repaint(tweaks: Map<String, String>) {
        val job = ui.now.painting ?: return
        ui.run {
            val reply = api.repaint(job.id, tweaks)
            if (reply is Reply.Ok) {
                remember(reply.value)
                look(reply.value)
            } else {
                ui.explain(reply)
            }
        }
    }

    /** Tries a painting that did not work again. */
    fun retry() {
        val job = ui.now.painting ?: return
        ui.run {
            val reply = api.retry(job.id)
            if (reply is Reply.Ok) look(job.id) else ui.explain(reply)
        }
    }

    private suspend fun remember(jobId: String) {
        try {
            pets.ask { core, _ -> core.paintingStarted(jobId) }
            pets.refresh()
        } catch (_: PetException) {
            ui.say(Note.Line(R.string.app_error_storage))
        }
    }
}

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
