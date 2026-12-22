package app.petcompanion.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.flow.PhotoReader
import app.petcompanion.flow.Screen
import app.petcompanion.flow.TWEAKS
import app.petcompanion.flow.Ui
import app.petcompanion.flow.hasPainting
import app.petcompanion.net.PaintingJob
import app.petcompanion.pet.fillIn
import kotlinx.coroutines.delay

/** Picks one photo, after saying plainly who will see it (F-03). It can always wait. */
@Composable
fun PhotoScreen(
    graph: AppGraph,
    ui: Ui,
    screen: Screen.Photo,
    pet: Named,
    note: String?,
) {
    val context = LocalContext.current
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { photo ->
            if (photo != null) graph.studio.usePhoto(screen.then) { PhotoReader(context).read(photo) }
        }
    Page(lineFor("app.photo.title.${pet.modeCode}", pet.name), if (ui.busy) line(R.string.app_common_working) else note) {
        Words(lineFor("studio.photos.privacy.${pet.modeCode}", pet.name))
        if (ui.signedIn) {
            MainButton(line(R.string.app_photo_pick), enabled = !ui.busy) {
                picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            }
        } else {
            MainButton(line(R.string.app_account_sign_in)) { graph.ui.go(Screen.Account(signIn = true, then = screen)) }
        }
        QuietButton(line(R.string.app_photo_later), enabled = !ui.busy) { graph.ui.go(screen.then) }
        // A photo can be on our side without a painting. The line above says it can always go.
        if (ui.signedIn && screen.then == Screen.Settings) DeleteArt(graph, ui, screen.then)
    }
}

/** How the painting is getting on, then "does this look like them?" and easy fixes (F-03). */
@Composable
fun PaintingScreen(
    graph: AppGraph,
    ui: Ui,
    screen: Screen.Painting,
    pet: Named,
    note: String?,
) {
    val job = ui.painting
    val card by graph.pets.card.collectAsState()
    val path = card?.artPath
    val art by produceState<ImageBitmap?>(null, path) { value = loadArt(path)?.asImageBitmap() }
    // Finished means the picture is here on the phone, not only painted.
    val ready = job?.status == "done" && hasPainting(card, job.id)
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(job?.id, job?.status, ready) {
        // Looks again now and then while this screen is in front. Nobody has to wait here.
        owner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (!ready && job?.status != "failed") {
                graph.studio.check()
                delay(LOOK_AGAIN_MILLIS)
            }
        }
    }
    val waiting = lineFor("studio.painting.in_progress.${pet.modeCode}", pet.name)
    Page(line(R.string.app_painting_title), note) {
        art?.let { Image(bitmap = it, contentDescription = pet.name, modifier = Modifier.fillMaxWidth()) }
        Words(if (job == null || (job.status == "done" && !ready)) waiting else fillIn(job.message, pet.name))
        when {
            ready && job != null -> {
                Finished(graph, ui, job, screen.then, pet)
            }

            job?.status == "failed" -> {
                if (job.canRetry) MainButton(line(R.string.app_painting_retry), !ui.busy) { graph.studio.retry() }
            }

            else -> {
                if (path == null) Words(line(R.string.app_painting_simple_shape, pet.name))
                QuietButton(line(R.string.app_painting_check), !ui.busy) { graph.studio.check() }
            }
        }
        QuietButton(line(R.string.app_common_continue)) { graph.ui.go(screen.then) }
        DeleteArt(graph, ui, screen.then)
    }
}

/** Deleting the photos and paintings, asked twice because it can't be undone. */
@Composable
private fun DeleteArt(
    graph: AppGraph,
    ui: Ui,
    then: Screen,
) {
    var sure by remember { mutableStateOf(false) }
    if (!sure) {
        QuietButton(line(R.string.app_art_delete), enabled = !ui.busy) { sure = true }
        return
    }
    Words(line(R.string.app_art_delete_body))
    MainButton(line(R.string.app_art_keep)) { sure = false }
    QuietButton(line(R.string.app_art_delete_confirm), enabled = !ui.busy) { graph.studio.deleteArt(then) }
}

@Composable
private fun Finished(
    graph: AppGraph,
    ui: Ui,
    job: PaintingJob,
    then: Screen,
    pet: Named,
) {
    var fixing by remember(job.id) { mutableStateOf(false) }
    var tweaks by remember(job.id) { mutableStateOf(emptyMap<String, String>()) }
    job.fixes?.let { Words(fillIn(it, pet.name)) }
    MainButton(line(R.string.app_painting_looks_right), enabled = !ui.busy) { graph.studio.looksRight(then) }
    if (!fixing) {
        QuietButton(line(R.string.app_painting_fix)) { fixing = true }
        return
    }
    for ((field, choices) in TWEAKS) {
        Text(lineFor("app.tweak.$field", pet.name), style = MaterialTheme.typography.titleMedium)
        Choices(choices.map { it to lineFor("app.tweak.$field.$it", pet.name) }, tweaks[field]) { choice ->
            tweaks = tweaks + (field to choice)
        }
    }
    MainButton(line(R.string.app_painting_again), enabled = !ui.busy && tweaks.isNotEmpty()) {
        graph.studio.repaint(tweaks)
    }
    QuietButton(line(R.string.app_painting_save_fixes), enabled = !ui.busy && tweaks.isNotEmpty()) {
        graph.studio.saveFixes(tweaks)
    }
}

private const val LOOK_AGAIN_MILLIS = 15_000L
