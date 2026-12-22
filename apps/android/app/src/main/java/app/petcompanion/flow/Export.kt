package app.petcompanion.flow

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** A photo or painting the backend keeps. [link] is a signed link that stops working after a while. */
data class KeptArt(
    val id: String,
    val petId: String,
    val isPhoto: Boolean,
    val link: String?,
    val name: String,
    /** For a repaint: the painting it was made from. */
    val parentId: String? = null,
    val failed: Boolean = false,
)

/** The photos and paintings listed in the account's export, or null if it cannot be read. */
fun artOf(account: ByteArray): List<KeptArt>? =
    try {
        val studio = JSONObject(String(account)).getJSONObject("data").optJSONObject("pet_studio")
        if (studio == null) emptyList() else photosIn(studio) + paintingsIn(studio)
    } catch (_: JSONException) {
        null
    }

private fun JSONArray?.rows(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).map { getJSONObject(it) }

private fun JSONObject.link(name: String): String? = if (isNull(name)) null else getString(name)

private fun photosIn(studio: JSONObject): List<KeptArt> =
    studio.optJSONArray("photos").rows().map {
        val id = it.getString("id")
        KeptArt(id, it.getString("pet_id"), isPhoto = true, it.link("download_link"), "photos/$id")
    }

private fun paintingsIn(studio: JSONObject): List<KeptArt> {
    val jobs = studio.optJSONArray("paintings").rows()
    return jobs.map {
        val id = it.getString("id")
        KeptArt(
            id = id,
            petId = it.getString("pet_id"),
            isPhoto = false,
            link = it.link("art_download_link"),
            name = "paintings/$id",
            parentId = it.link("parent_job_id"),
            failed = it.optString("status") == "failed",
        )
    }
}

/** Whether the account's export says the included first painting of this pet was already started. */
fun firstPaintingUsed(
    account: ByteArray,
    petId: String,
): Boolean =
    try {
        val studio = JSONObject(String(account)).getJSONObject("data").optJSONObject("pet_studio")
        studio?.optJSONArray("painting_usage").rows().any {
            it.getString("pet_id") == petId && it.getString("kind") == "first_painting"
        }
    } catch (_: JSONException) {
        false
    }

/** Links to an artist's fixed paintings, with the names to save them under. */
private fun artistFixes(account: ByteArray): List<Pair<String, String>> =
    try {
        val studio = JSONObject(String(account)).getJSONObject("data").optJSONObject("pet_studio")
        studio?.optJSONArray("likeness_checks").rows().mapNotNull { row ->
            row.link("fixed_art_download_link")?.let { "paintings/${row.getString("job_id")}-artist" to it }
        }
    } catch (_: JSONException) {
        emptyList()
    }

private fun ZipOutputStream.put(
    name: String,
    bytes: ByteArray,
) {
    putNextEntry(ZipEntry(name))
    write(bytes)
    closeEntry()
}

/**
 * Writes one ZIP with the pet's memories, the account's data, and every photo and painting itself.
 * Returns false if something the account lists could not be fetched with [download].
 */
suspend fun writeExport(
    out: OutputStream,
    memories: String?,
    account: ByteArray?,
    painting: File?,
    download: suspend (String) -> ByteArray?,
): Boolean {
    val zip = ZipOutputStream(out)
    if (memories != null) zip.put("pet.json", memories.toByteArray())
    if (painting?.isFile == true) {
        val bytes = painting.readBytes()
        zip.put("painting.${imageEnding(bytes)}", bytes)
    }
    var whole = true
    if (account != null) {
        zip.put("account.json", account)
        val art = artOf(account)
        // A painting without a link was never finished. A photo always has one.
        whole = art != null && art.none { it.isPhoto && it.link == null }
        val files = art.orEmpty().mapNotNull { item -> item.link?.let { item.name to it } } + artistFixes(account)
        for ((name, link) in files) {
            val bytes = download(link)
            if (bytes == null) whole = false else zip.put("$name.${imageEnding(bytes)}", bytes)
        }
    }
    zip.finish()
    return whole
}

/** The file ending for an image, read from its first bytes. */
fun imageEnding(image: ByteArray): String =
    when {
        image.firstOrNull() == 0xFF.toByte() -> "jpg"
        String(image.copyOf(4), Charsets.ISO_8859_1) == "RIFF" -> "webp"
        else -> "png"
    }
