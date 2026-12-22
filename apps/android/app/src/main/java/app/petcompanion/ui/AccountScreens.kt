package app.petcompanion.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.flow.Screen
import app.petcompanion.flow.Ui
import app.petcompanion.flow.birthDate
import java.time.LocalDate

/** Welcome, the age gate, a parent's consent, and the account. */
@Composable
fun AccountScreens(
    graph: AppGraph,
    ui: Ui,
    screen: Screen,
    note: String?,
) {
    when (screen) {
        is Screen.AgeGate -> AgeGate(graph, ui, note)
        is Screen.MinorClosed -> MinorClosed(graph)
        is Screen.Parent -> AskParent(graph, ui, note)
        is Screen.Account -> Account(graph, ui, screen, note)
        else -> Welcome(graph, note)
    }
}

@Composable
private fun Welcome(
    graph: AppGraph,
    note: String?,
) {
    Page(line(R.string.app_welcome_title), note) {
        Words(line(R.string.app_welcome_body))
        MainButton(line(R.string.app_welcome_start)) { graph.ui.go(Screen.AgeGate) }
        QuietButton(line(R.string.app_welcome_sign_in)) { graph.ui.go(Screen.Account(signIn = true)) }
    }
}

@Composable
private fun AgeGate(
    graph: AppGraph,
    ui: Ui,
    note: String?,
) {
    var day by rememberSaveable { mutableStateOf("") }
    var month by rememberSaveable { mutableStateOf("") }
    var year by rememberSaveable { mutableStateOf("") }
    Page(line(R.string.app_age_title), note) {
        Words(line(R.string.app_age_body))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val part = Modifier.weight(1f)
            Field(day, line(R.string.app_age_day), KeyboardType.Number, part) { day = it.take(2) }
            Field(month, line(R.string.app_age_month), KeyboardType.Number, part) { month = it.take(2) }
            Field(year, line(R.string.app_age_year), KeyboardType.Number, part) { year = it.take(4) }
        }
        MainButton(line(R.string.app_common_continue), enabled = !ui.busy) {
            graph.account.checkAge(birthDate(day, month, year, LocalDate.now()))
        }
    }
}

@Composable
private fun MinorClosed(graph: AppGraph) {
    Page(line(R.string.app_minor_closed_title)) {
        Words(line(R.string.app_minor_closed_body))
        MainButton(line(R.string.app_common_back)) { graph.ui.go(Screen.Welcome) }
    }
}

@Composable
private fun AskParent(
    graph: AppGraph,
    ui: Ui,
    note: String?,
) {
    var email by rememberSaveable { mutableStateOf("") }
    Page(line(R.string.app_parent_title), note) {
        Words(line(R.string.app_parent_body))
        Field(email, line(R.string.app_parent_email), KeyboardType.Email) { email = it }
        MainButton(line(R.string.app_parent_send), enabled = !ui.busy && email.isNotBlank()) {
            graph.account.askParent(email)
        }
        if (ui.draft.consent != null) {
            MainButton(line(R.string.app_common_continue)) { graph.ui.go(Screen.Account(signIn = false)) }
        }
    }
}

@Composable
private fun Account(
    graph: AppGraph,
    ui: Ui,
    screen: Screen.Account,
    note: String?,
) {
    var email by rememberSaveable { mutableStateOf("") }
    // Not saveable: a password is never written to the phone, even for a moment.
    var password by remember { mutableStateOf("") }
    val ready = !ui.busy && email.isNotBlank() && password.length >= if (screen.signIn) 1 else MIN_PASSWORD
    Page(line(if (screen.signIn) R.string.app_account_sign_in_title else R.string.app_account_title), note) {
        if (!screen.signIn) Words(line(R.string.app_account_body))
        Field(email, line(R.string.app_account_email), KeyboardType.Email) { email = it }
        Field(password, line(R.string.app_account_password), KeyboardType.Password) { password = it }
        if (screen.signIn) {
            MainButton(line(R.string.app_account_sign_in), enabled = ready) { graph.account.signIn(email, password) }
            if (screen.then == null) {
                QuietButton(line(R.string.app_account_need_one)) { graph.ui.go(Screen.AgeGate) }
            }
        } else {
            Words(line(R.string.app_account_password_hint))
            MainButton(line(R.string.app_account_create), enabled = ready) { graph.account.signUp(email, password) }
            QuietButton(line(R.string.app_account_have_one)) { graph.ui.go(Screen.Account(signIn = true)) }
        }
    }
}

private const val MIN_PASSWORD = 12
