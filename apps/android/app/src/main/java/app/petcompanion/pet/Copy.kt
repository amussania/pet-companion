package app.petcompanion.pet

import android.annotation.SuppressLint
import android.content.Context

/** Puts values into a line from docs/copy, for example "{pet_name} wags." */
fun fillIn(
    line: String,
    petName: String,
    vararg values: Pair<String, String>,
): String = values.fold(line) { text, (name, value) -> text.replace("{$name}", value) }.replace("{pet_name}", petName)

/** The resource name tools/gen-android-strings.js gives a copy key. */
fun resourceName(key: String): String = key.replace('.', '_')

/** Text whose key comes from the core, for example "pet.does.wag.home". All text lives in docs/copy. */
object Copy {
    /** The line for [key], or an empty string if there is none: never a raw key on screen. */
    @SuppressLint("DiscouragedApi")
    fun text(
        context: Context,
        key: String,
        petName: String,
    ): String {
        val id = context.resources.getIdentifier(resourceName(key), "string", context.packageName)
        return if (id == 0) "" else fillIn(context.getString(id), petName)
    }
}
