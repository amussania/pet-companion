package app.petcompanion.anim.puppet

import app.petcompanion.anim.Facing
import org.json.JSONException
import org.json.JSONObject

/** Where the manifest of a body's puppet lives in the app's assets. */
fun puppetAsset(templateId: String): String = "puppet/$templateId/manifest.json"

/** Reads a manifest, or null if anything in it is missing or makes no sense: then there is no puppet. */
fun readPuppet(text: String): Puppet? =
    try {
        val json = JSONObject(text)
        val list = json.getJSONArray("layers")
        val width = json.getInt("width")
        val height = json.getInt("height")
        val faces = Facing.entries.find { it.name.lowercase() == json.getString("faces") }
        val layers = if (list.length() <= MOST_LAYERS) List(list.length()) { readLayer(list.getJSONObject(it)) } else emptyList()
        val sound =
            json.getInt("version") == 1 &&
                width in 1..MOST_SIDE &&
                height in 1..MOST_SIDE &&
                layers.all { it != null && it.fits(width, height) }
        val known = layers.filterNotNull()
        val whole = listOf(Part.BODY, Part.HEAD).all { part -> known.count { it.part == part } == 1 }
        if (sound && whole && faces != null) Puppet(faces, width, height, known.sortedBy { it.z }) else null
    } catch (_: JSONException) {
        null
    }

private fun readLayer(json: JSONObject): Layer? {
    val part = Part.entries.find { it.code == json.getString("part") } ?: return null
    return Layer(
        part = part,
        file = json.getString("file"),
        x = json.getInt("x"),
        y = json.getInt("y"),
        width = json.getInt("width"),
        height = json.getInt("height"),
        pivotX = json.getInt("pivot_x"),
        pivotY = json.getInt("pivot_y"),
        z = json.getInt("z"),
    )
}

/** On the drawing, turning about a point on it, and in a plain file next to the manifest. */
private fun Layer.fits(
    wide: Int,
    tall: Int,
): Boolean =
    width in 1..wide &&
        height in 1..tall &&
        x in 0..wide - width &&
        y in 0..tall - height &&
        pivotX in 0..wide &&
        pivotY in 0..tall &&
        FILE_NAME.matches(file)

private val FILE_NAME = Regex("[a-z0-9_]{1,40}\\.png")
private const val MOST_LAYERS = 12
private const val MOST_SIDE = 1_024
