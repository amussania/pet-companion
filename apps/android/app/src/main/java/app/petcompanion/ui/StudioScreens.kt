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
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.flow.PhotoReader
import app.petcompanion.flow.Screen
import app.petcompanion.flow.TWEAKS
import app.petcompanion.flow.Ui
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
    LaunchedEffect(job?.id, job?.status) {
        // Looks again now and then while this screen is open. Nobody has to wait here.
        while (job?.status != "done" && job?.status != "failed") {
            graph.studio.check()
            delay(LOOK_AGAIN_MILLIS)
        }
    }
    Page(line(R.string.app_painting_title), note) {
        art?.let { Image(bitmap = it, contentDescription = pet.name, modifier = Modifier.fillMaxWidth()) }
        Words(job?.let { fillIn(it.message, pet.name) } ?: lineFor("studio.painting.in_progress.${pet.modeCode}", pet.name))
        when (job?.status) {
            "done" -> Finished(graph, ui, job, screen.then, pet)
            "failed" -> if (job.canRetry) MainButton(line(R.string.app_painting_retry), !ui.busy) { graph.studio.retry() }
            else -> QuietButton(line(R.string.app_painting_check), !ui.busy) { graph.studio.check() }
        }
        QuietButton(line(R.string.app_common_continue)) { graph.ui.go(screen.then) }
    }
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
}

private const val LOOK_AGAIN_MILLIS = 15_000L
