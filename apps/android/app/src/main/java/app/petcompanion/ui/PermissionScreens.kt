package app.petcompanion.ui

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import app.petcompanion.AppGraph
import app.petcompanion.R
import app.petcompanion.flow.Screen
import app.petcompanion.mayNotify

/** Explains each permission before Android asks, and works without every one of them. */
@Composable
fun PermissionScreens(
    graph: AppGraph,
    screen: Screen,
    pet: Named,
    returns: Int,
) {
    when (screen) {
        is Screen.Overlay -> OverlayScreen(graph, screen.then, pet, returns)
        is Screen.Notifications -> NotificationScreen(graph, screen.then, returns)
        is Screen.Battery -> BatteryScreen(graph, screen.then)
        else -> Unit
    }
}

/** Opens one of Android's settings pages, if this phone has it. */
private fun open(
    context: Context,
    page: Intent,
) {
    try {
        context.startActivity(page)
    } catch (_: ActivityNotFoundException) {
        context.startActivity(Intent(Settings.ACTION_SETTINGS))
    }
}

@Composable
private fun OverlayScreen(
    graph: AppGraph,
    then: Screen,
    pet: Named,
    returns: Int,
) {
    val context = LocalContext.current
    var asked by rememberSaveable { mutableStateOf(false) }
    val letOut = {
        graph.settings.setOverlay(true)
        graph.ui.go(then)
    }
    LaunchedEffect(returns) {
        if (asked && Settings.canDrawOverlays(context)) letOut()
    }
    Page(line(R.string.app_overlay_title, pet.name)) {
        Words(line(R.string.app_overlay_body, pet.name))
        MainButton(line(R.string.app_overlay_open_settings)) {
            if (Settings.canDrawOverlays(context)) {
                letOut()
            } else {
                asked = true
                val page = Uri.fromParts("package", context.packageName, null)
                open(context, Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, page))
            }
        }
        QuietButton(line(R.string.app_common_not_now)) { graph.ui.go(then) }
    }
}

@Composable
private fun NotificationScreen(
    graph: AppGraph,
    then: Screen,
    returns: Int,
) {
    val context = LocalContext.current
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { graph.ui.go(then) }
    LaunchedEffect(returns) {
        if (mayNotify(context)) graph.ui.go(then)
    }
    Page(line(R.string.app_notifications_title)) {
        Words(line(R.string.app_notifications_body))
        MainButton(line(R.string.app_notifications_allow)) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                ask.launch(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                graph.ui.go(then)
            }
        }
        // Android asks only twice. After that its own settings page is the only way.
        QuietButton(line(R.string.app_overlay_open_settings)) {
            val page = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            open(context, page.putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName))
        }
        QuietButton(line(R.string.app_common_not_now)) { graph.ui.go(then) }
    }
}

@Composable
private fun BatteryScreen(
    graph: AppGraph,
    then: Screen,
) {
    val context = LocalContext.current
    Page(line(R.string.app_battery_title)) {
        Words(line(R.string.app_battery_body))
        MainButton(line(R.string.app_battery_open)) {
            // The app's own page, where Android keeps its battery setting. No special permission.
            val page = Uri.fromParts("package", context.packageName, null)
            open(context, Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, page))
        }
        QuietButton(line(R.string.app_common_close)) { graph.ui.go(then) }
    }
}
