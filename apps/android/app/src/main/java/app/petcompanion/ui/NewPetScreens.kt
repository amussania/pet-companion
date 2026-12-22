package app.petcompanion.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.core.PetMode
import app.petcompanion.core.quizQuestions
import app.petcompanion.flow.Screen
import app.petcompanion.flow.Ui

/** Home or Forever, the pet's name and body, and the quirk quiz (F-02). */
@Composable
fun NewPetScreens(
    graph: AppGraph,
    ui: Ui,
    screen: Screen,
    pet: Named,
    note: String?,
) {
    when (screen) {
        is Screen.NamePet -> NamePet(graph, ui, pet, note)
        is Screen.Quiz -> Quiz(graph, ui, screen, pet, note)
        else -> ChooseMode(graph, ui, note)
    }
}

/** Two equal choices. Neither is picked for the person (X-04). */
@Composable
private fun ChooseMode(
    graph: AppGraph,
    ui: Ui,
    note: String?,
) {
    Page(line(R.string.app_mode_title), note) {
        Words(line(R.string.app_mode_body))
        MainButton(line(R.string.app_mode_home)) { graph.model.chooseMode(PetMode.HOME) }
        Words(line(R.string.app_mode_home_body))
        MainButton(line(R.string.app_mode_forever)) { graph.model.chooseMode(PetMode.FOREVER) }
        Words(line(R.string.app_mode_forever_body))
        // Signed in rather than signed up: there may be a pet on another phone.
        if (ui.draft.birthDate.isEmpty()) Words(line(R.string.app_mode_other_phone))
        QuietButton(line(R.string.app_room_settings), enabled = !ui.busy) { graph.settings.open(Screen.Mode) }
    }
}

/** One choice out of a few. */
@Composable
fun Choices(
    options: List<Pair<String, String>>,
    chosen: String?,
    onChoose: (String) -> Unit,
) {
    Column(modifier = Modifier.selectableGroup()) {
        for ((code, text) in options) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .selectable(selected = code == chosen, role = Role.RadioButton) { onChoose(code) },
            ) {
                RadioButton(selected = code == chosen, onClick = null)
                Text(text)
            }
        }
    }
}

@Composable
private fun NamePet(
    graph: AppGraph,
    ui: Ui,
    pet: Named,
    note: String?,
) {
    var name by rememberSaveable { mutableStateOf(ui.draft.name) }
    var species by rememberSaveable { mutableStateOf(ui.draft.species) }
    var size by rememberSaveable { mutableStateOf(ui.draft.size ?: "medium") }
    val kinds = listOf("dog" to line(R.string.app_species_dog), "cat" to line(R.string.app_species_cat))
    val sizes =
        listOf(
            "small" to line(R.string.app_size_small),
            "medium" to line(R.string.app_size_medium),
            "large" to line(R.string.app_size_large),
        )
    Page(lineFor("app.name_pet.title.${pet.modeCode}", pet.name), note) {
        Field(name, line(R.string.app_name_pet_name)) { name = it.take(MAX_NAME) }
        Text(line(R.string.app_species_title), style = MaterialTheme.typography.titleMedium)
        Choices(kinds, species) { species = it }
        Text(line(R.string.app_size_title), style = MaterialTheme.typography.titleMedium)
        Choices(sizes, size) { size = it }
        MainButton(line(R.string.app_common_continue), enabled = name.isNotBlank() && species != null) {
            species?.let { graph.model.namePet(name, it, size) }
        }
    }
}

@Composable
private fun Quiz(
    graph: AppGraph,
    ui: Ui,
    screen: Screen.Quiz,
    pet: Named,
    note: String?,
) {
    val questions = remember { quizQuestions() }
    val question = questions.getOrNull(screen.index) ?: return
    val place =
        line(
            R.string.app_quiz_progress,
            pet.name,
            "current" to "${screen.index + 1}",
            "total" to "${questions.size}",
        )
    val options = question.answers.map { it to lineFor("quiz.${question.id}.$it", pet.name) }
    Page(lineFor("quiz.${question.id}.${pet.modeCode}", pet.name), note) {
        if (screen.index == 0) Words(lineFor("app.quiz.intro.${pet.modeCode}", pet.name))
        Words(place)
        for ((code, text) in options) {
            MainButton(text, enabled = !ui.busy) {
                graph.model.answerQuiz(question.id, code, screen.index, questions.size)
            }
        }
        QuietButton(line(R.string.app_common_skip), enabled = !ui.busy) {
            graph.model.answerQuiz(question.id, null, screen.index, questions.size)
        }
    }
}

private const val MAX_NAME = 40
