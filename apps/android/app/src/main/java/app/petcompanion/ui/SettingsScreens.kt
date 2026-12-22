package app.petcompanion.ui

import android.app.TimePickerDialog
import android.content.Context
import android.provider.Settings
import android.text.format.DateFormat
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.core.CareSettings
import app.petcompanion.flow.Screen
import app.petcompanion.flow.Ui
import java.util.Calendar

/** Settings, how long to rest or pause, and deletion. */
@Composable
fun SettingsScreens(
    graph: AppGraph,
    ui: Ui,
    screen: Screen,
    pet: Named,
    note: String?,
) {
    when (screen) {
        is Screen.Away -> AwayScreen(graph, ui, screen.kind, pet, note)
        is Screen.Delete -> DeleteScreen(graph, ui, note)
        else -> ui.settings?.let { SettingsScreen(graph, ui, it, note) }
    }
}

@Composable
private fun Heading(text: String) =
    Text(text = text, style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })

@Composable
private fun exportAction(graph: AppGraph): () -> Unit {
    val context = LocalContext.current
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { file ->
            if (file != null) graph.settings.export { context.contentResolver.openOutputStream(file) }
        }
    return { picker.launch("pet-memories.zip") }
}

/** Rest, pause, export and delete come first: always here, never hidden (rule 10, X-02). */
@Composable
private fun SettingsScreen(
    graph: AppGraph,
    ui: Ui,
    settings: CareSettings,
    note: String?,
) {
    val context = LocalContext.current
    val export = exportAction(graph)
    val free = !ui.busy
    Page(line(R.string.app_settings_title), note) {
        Heading(line(R.string.app_settings_leaving))
        QuietButton(line(R.string.settings_rest), free) { graph.ui.go(Screen.Away("rest")) }
        QuietButton(line(R.string.settings_pause), free) { graph.ui.go(Screen.Away("pause")) }
        QuietButton(line(R.string.settings_export), free, export)
        QuietButton(line(R.string.settings_delete), free) { graph.ui.go(Screen.Delete) }
        Heading(line(R.string.app_settings_day))
        SwitchRow(line(R.string.app_overlay_on), settings.overlayOn && Settings.canDrawOverlays(context)) { on ->
            if (on && !Settings.canDrawOverlays(context)) {
                graph.ui.go(Screen.Overlay(Screen.Room))
            } else {
                graph.settings.setOverlay(on)
            }
        }
        DaySettings(settings) { graph.settings.save(it) }
        QuietButton(line(R.string.app_battery_title)) { graph.ui.go(Screen.Battery(Screen.Settings)) }
        QuietButton(line(R.string.app_settings_photo)) { graph.ui.go(Screen.Photo(Screen.Room)) }
        if (ui.signedIn) {
            QuietButton(line(R.string.app_settings_sign_out), free) { graph.settings.signOut() }
        } else {
            QuietButton(line(R.string.app_account_sign_in), free) {
                graph.ui.go(Screen.Account(signIn = true, then = Screen.Settings))
            }
        }
        MainButton(line(R.string.app_common_back)) { graph.ui.go(Screen.Room) }
    }
}

@Composable
private fun DaySettings(
    now: CareSettings,
    save: (CareSettings) -> Unit,
) {
    SwitchRow(line(R.string.app_settings_reminders), now.remindersOn) { save(now.copy(remindersOn = it)) }
    SwitchRow(line(R.string.app_settings_vibration), now.vibrationOn) { save(now.copy(vibrationOn = it)) }
    SwitchRow(line(R.string.app_settings_sleep), now.sleepOn) { save(now.copy(sleepOn = it)) }
    TimeRow(line(R.string.app_settings_bedtime), now.bedtimeMinute) { save(now.copy(bedtimeMinute = it)) }
    TimeRow(line(R.string.app_settings_wake), now.wakeMinute) { save(now.copy(wakeMinute = it)) }
    TimeRow(line(R.string.app_settings_quiet_start), now.quietStartMinute) { save(now.copy(quietStartMinute = it)) }
    TimeRow(line(R.string.app_settings_quiet_end), now.quietEndMinute) { save(now.copy(quietEndMinute = it)) }
    TimeRow(line(R.string.app_settings_dinner_start), now.dinnerStartMinute) { save(now.copy(dinnerStartMinute = it)) }
    TimeRow(line(R.string.app_settings_dinner_end), now.dinnerEndMinute) { save(now.copy(dinnerEndMinute = it)) }
}

/** A minute of the day the way this phone writes times. */
private fun clockText(
    context: Context,
    minute: Int,
): String {
    val time = Calendar.getInstance()
    time.set(Calendar.HOUR_OF_DAY, minute / 60)
    time.set(Calendar.MINUTE, minute % 60)
    return DateFormat.getTimeFormat(context).format(time.time)
}

@Composable
private fun TimeRow(
    text: String,
    minute: UShort,
    onChange: (UShort) -> Unit,
) {
    val context = LocalContext.current
    val now = minute.toInt()
    val pick = {
        TimePickerDialog(
            context,
            { _, hour, min -> onChange((hour * 60 + min).toUShort()) },
            now / 60,
            now % 60,
            DateFormat.is24HourFormat(context),
        ).show()
    }
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(text = text, modifier = Modifier.weight(1f))
        TextButton(onClick = pick) { Text(clockText(context, now)) }
    }
}

/** For how long. Free forever, and nothing changes meanwhile (F-33). */
@Composable
private fun AwayScreen(
    graph: AppGraph,
    ui: Ui,
    kind: String,
    pet: Named,
    note: String?,
) {
    Page(line(R.string.app_away_title), note) {
        Words(line(R.string.app_away_body, pet.name))
        MainButton(line(R.string.app_away_day), !ui.busy) { graph.settings.beginAway(kind, 1) }
        MainButton(line(R.string.app_away_week), !ui.busy) { graph.settings.beginAway(kind, 7) }
        MainButton(line(R.string.app_away_open), !ui.busy) { graph.settings.beginAway(kind, null) }
        QuietButton(line(R.string.app_common_back)) { graph.ui.go(Screen.Settings) }
    }
}

/** Says plainly that it can't be undone, before anything happens. */
@Composable
private fun DeleteScreen(
    graph: AppGraph,
    ui: Ui,
    note: String?,
) {
    var password by remember { mutableStateOf("") }
    val export = exportAction(graph)
    Page(line(R.string.app_delete_title), note) {
        if (graph.settings.onlyPhoneLeft) {
            MainButton(line(R.string.app_common_try_again), !ui.busy) { graph.settings.retryErasing() }
            return@Page
        }
        Words(line(R.string.app_delete_body))
        MainButton(line(R.string.app_delete_keep)) { graph.ui.go(Screen.Settings) }
        QuietButton(line(R.string.app_delete_export_first), !ui.busy, export)
        if (ui.signedIn) {
            Field(password, line(R.string.app_delete_password), KeyboardType.Password) { password = it }
            QuietButton(line(R.string.app_delete_confirm), !ui.busy && password.isNotEmpty()) {
                graph.settings.deleteEverything(password)
            }
        } else {
            Words(line(R.string.error_unauthorized))
            QuietButton(line(R.string.app_account_sign_in)) {
                graph.ui.go(Screen.Account(signIn = true, then = Screen.Delete))
            }
        }
    }
}
