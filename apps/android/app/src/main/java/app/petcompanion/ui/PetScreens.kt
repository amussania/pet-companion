package app.petcompanion.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.core.PetCard
import app.petcompanion.core.PetMode
import app.petcompanion.flow.Screen
import app.petcompanion.flow.Ui
import app.petcompanion.flow.backFrom

/** The name to use in copy: the pet's, or the one being typed during onboarding. */
data class Named(
    val name: String,
    val modeCode: String,
)

private fun named(
    ui: Ui,
    card: PetCard?,
): Named = Named(card?.name ?: ui.draft.name, card?.modeCode ?: draftCode(ui.draft.mode))

/** The last part of a copy key for a mode that is not saved in the core yet. */
private fun draftCode(mode: PetMode?): String = (mode ?: PetMode.HOME).name.lowercase()

/** Shows the current screen. [returns] goes up each time the person comes back to the app. */
@Composable
fun PetScreens(
    graph: AppGraph,
    returns: Int,
) {
    val ui by graph.ui.state.collectAsState()
    val card by graph.pets.card.collectAsState()
    val pet = named(ui, card)
    val note = wordsOf(ui.note, pet.name, pet.modeCode)
    val back = backFrom(ui.screen, ui.settingsBack)
    // While something is on its way, back waits instead of leaving the app.
    BackHandler(enabled = back != null) { if (back != null && !ui.busy) graph.ui.go(back) }
    when (val screen = ui.screen) {
        is Screen.Loading -> {
            Words(line(R.string.app_common_working))
        }

        is Screen.Broken -> {
            Page(line(R.string.app_name), line(R.string.app_error_storage)) {
                MainButton(line(R.string.app_common_try_again), enabled = !ui.busy) { graph.model.start() }
                QuietButton(line(R.string.app_room_settings), enabled = !ui.busy) { graph.settings.open(Screen.Broken) }
            }
        }

        is Screen.Welcome, is Screen.AgeGate, is Screen.MinorClosed, is Screen.Parent, is Screen.Account -> {
            AccountScreens(graph, ui, screen, note)
        }

        is Screen.Mode, is Screen.NamePet, is Screen.Quiz -> {
            NewPetScreens(graph, ui, screen, pet, note)
        }

        is Screen.Photo -> {
            PhotoScreen(graph, ui, screen, pet, note)
        }

        is Screen.Painting -> {
            PaintingScreen(graph, ui, screen, pet, note)
        }

        is Screen.Meeting -> {
            card?.let { MeetingScreen(graph, ui, it, note) }
        }

        is Screen.Room -> {
            card?.let { RoomScreen(graph, ui, it, note) }
        }

        is Screen.Overlay, is Screen.Notifications, is Screen.Battery -> {
            PermissionScreens(graph, screen, pet, returns)
        }

        is Screen.Settings, is Screen.Away, is Screen.Delete, is Screen.RemoveHere, is Screen.PhoneLeft -> {
            SettingsScreens(graph, ui, card, pet, note)
        }
    }
}
