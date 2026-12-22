package app.petcompanion.ui

import android.view.View
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetEvent
import app.petcompanion.core.treats
import app.petcompanion.flow.Screen
import app.petcompanion.flow.Ui
import app.petcompanion.pet.Copy
import app.petcompanion.stage.PetDirector
import app.petcompanion.stage.PetTouchListener
import app.petcompanion.stage.Touch
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** The pet at home in the app. Settings is one tap away, so leaving is never more than two (rule 10). */
@Composable
fun RoomScreen(
    graph: AppGraph,
    ui: Ui,
    card: PetCard,
    note: String?,
) {
    val shown by graph.pets.shown.collectAsState()
    val view = shown?.view
    val whole =
        Modifier
            .fillMaxSize()
            .safeDrawingPadding()
            .padding(16.dp)
    Column(modifier = whole, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = { graph.settings.open() }) { Text(line(R.string.app_room_settings)) }
        }
        if (card.away == null) {
            NoteLine(view?.let { lineFor(it.textKey, card.name) })
        }
        AtHome(graph, ui, card)
        NoteLine(note)
    }
}

@Composable
private fun ColumnScope.AtHome(
    graph: AppGraph,
    ui: Ui,
    card: PetCard,
) {
    // A new painting or body means a new animator.
    key(card.templateId, card.artPath) {
        val context = LocalContext.current
        val owner = LocalLifecycleOwner.current
        val stage = remember { RoomStage(context, graph.animators(context).animatorFor(card.templateId)) }
        val director = remember { PetDirector(stage, { event -> graph.scope.launch { graph.pets.send(event) } }) }
        DisposableEffect(stage) {
            stage.animator.view.setOnClickListener { touched(Touch.Tap, graph, director) }
            stage.animator.view.setOnTouchListener(
                PetTouchListener(stage.animator.view) { touched(it, graph, director) },
            )
            onDispose { stage.release() }
        }
        LaunchedEffect(stage) {
            stage.animator.show(loadArt(card.artPath))
            stage.ready.first { it }
            // Only while the app is in front: a room nobody sees must not cost any battery.
            owner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
                graph.pets.shown.collect { latest ->
                    if (latest != null) {
                        stage.animator.view.visibility = if (latest.view.visible) View.VISIBLE else View.INVISIBLE
                        stage.animator.view.contentDescription = Copy.text(context, latest.view.textKey, card.name)
                        graph.touchFeel.play(latest)
                        director.show(latest.view)
                    }
                }
            }
        }
        AndroidView(factory = { stage }, modifier = Modifier.fillMaxWidth().weight(1f))
        Things(graph, ui, card, director)
    }
}

private fun touched(
    touch: Touch,
    graph: AppGraph,
    director: PetDirector,
) {
    when (touch) {
        Touch.Tap -> graph.scope.launch { graph.pets.send(PetEvent.Tap) }
        Touch.Stroke -> graph.scope.launch { graph.pets.send(PetEvent.Petted) }
        Touch.PickUp -> director.pickUp()
        is Touch.Carry -> director.carry(touch.dx.roundToInt(), touch.dy.roundToInt())
        Touch.Drop -> director.drop()
    }
}

/** What to do together, or the way back from a rest or a pause. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Things(
    graph: AppGraph,
    ui: Ui,
    card: PetCard,
    director: PetDirector,
) {
    val away = card.away
    if (away != null) {
        val resting = away.kind == "rest"
        val mode = card.modeCode
        Words(if (resting) lineFor("app.room.resting.$mode", card.name) else line(R.string.app_room_paused))
        val back = if (resting) lineFor("app.room.wake.$mode", card.name) else line(R.string.app_room_resume)
        MainButton(back, !ui.busy) { graph.settings.endAway() }
        return
    }
    Words(line(R.string.app_room_pet_hint, card.name))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        // Treats are there only if the person has feeding on (F-13).
        for (treat in if (card.feeding) treats() else emptyList()) {
            Thing(lineFor("treat.$treat", card.name)) { graph.scope.launch { graph.pets.send(PetEvent.Fed) } }
        }
        Thing(line(R.string.app_room_ball)) { director.throwBall() }
        Thing(line(R.string.app_room_call, card.name)) {
            graph.scope.launch { graph.pets.send(PetEvent.CalledByName) }
        }
        if (card.paintingJobId != null) {
            Thing(line(R.string.app_room_painting)) { graph.ui.go(Screen.Painting(Screen.Room)) }
        }
    }
}

@Composable
private fun Thing(
    text: String,
    onClick: () -> Unit,
) = FilledTonalButton(onClick = onClick) { Text(text) }
