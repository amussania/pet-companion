package app.petcompanion.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.core.FirstMeetingPlan
import app.petcompanion.core.PetCard
import app.petcompanion.flow.Screen
import app.petcompanion.flow.Ui
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** How many times the first meeting has been started when the screen opens: once, or not at all. */
fun startsAtOpen(plan: FirstMeetingPlan): Int = if (plan.autoplay) 1 else 0

/**
 * The first meeting (F-01). The core says whether it may start by itself. In Forever mode it
 * never does: a big Play button waits for as long as the person likes (rule 7).
 */
@Composable
fun MeetingScreen(
    graph: AppGraph,
    ui: Ui,
    card: PetCard,
    note: String?,
) {
    LaunchedEffect(card.id) { graph.model.prepareMeeting() }
    val plan = ui.meeting
    Page(lineFor("app.reveal.title.${card.modeCode}", card.name), note) {
        if (plan != null) {
            Meeting(graph, ui, card, plan)
        } else if (note != null) {
            MainButton(line(R.string.app_common_try_again)) { graph.scope.launch { graph.model.prepareMeeting() } }
        }
        // Nobody has to watch this first to leave or to delete everything (rule 10).
        QuietButton(line(R.string.app_room_settings), enabled = !ui.busy) { graph.settings.open(Screen.Meeting) }
    }
}

@Composable
private fun Meeting(
    graph: AppGraph,
    ui: Ui,
    card: PetCard,
    plan: FirstMeetingPlan,
) {
    val context = LocalContext.current
    val animator = remember { graph.animators(context).animatorFor(card.templateId) }
    var starts by remember(plan) { mutableIntStateOf(startsAtOpen(plan)) }
    var met by remember(plan) { mutableStateOf(false) }
    DisposableEffect(animator) { onDispose { animator.release() } }
    LaunchedEffect(animator) { animator.show(loadArt(card.artPath)) }
    LaunchedEffect(starts) {
        if (starts > 0) {
            for (move in plan.moves) {
                animator.play(move)
                delay(MOVE_MILLIS)
            }
            met = true
        }
    }
    if (starts == 0) {
        // The pet is not on screen yet: nobody is surprised by it.
        Words(line(R.string.app_reveal_forever_body))
        Button(onClick = { starts = 1 }, modifier = Modifier.fillMaxWidth().heightIn(min = 96.dp)) {
            Text(line(R.string.app_reveal_play), style = MaterialTheme.typography.headlineSmall)
        }
        return
    }
    AndroidView(factory = { animator.view }, modifier = Modifier.fillMaxWidth().height(280.dp))
    Words(lineFor(plan.textKey, card.name))
    if (met) {
        MainButton(line(R.string.app_reveal_continue), enabled = !ui.busy) { graph.model.finishMeeting() }
        QuietButton(line(R.string.app_reveal_replay)) {
            met = false
            starts += 1
        }
    }
}

private const val MOVE_MILLIS = 2_200L
