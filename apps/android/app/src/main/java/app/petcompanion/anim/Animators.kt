package app.petcompanion.anim

import android.content.Context
import app.petcompanion.anim.puppet.PuppetPetView
import app.petcompanion.anim.puppet.puppetAsset
import app.petcompanion.anim.puppet.readPuppet
import java.io.IOException

/** The animators this app has. [context] is a screen's or a window's own context. */
fun petAnimators(context: Context): PetAnimators =
    PetAnimators(
        hasAsset = { path -> readAsset(context, path) != null },
        placeholder = { SpritePetView(context) },
        puppet = { templateId -> puppetFor(context, templateId) },
    )

/** The puppet for a body, or null when there is no manifest for it or the manifest makes no sense. */
private fun puppetFor(
    context: Context,
    templateId: String,
): PetAnimator? =
    readAsset(context, puppetAsset(templateId))
        ?.let { readPuppet(it.decodeToString()) }
        ?.let { PuppetPetView(context, templateId, it) }

private fun readAsset(
    context: Context,
    path: String,
): ByteArray? =
    try {
        context.assets.open(path).use { it.readBytes() }
    } catch (_: IOException) {
        null
    }
