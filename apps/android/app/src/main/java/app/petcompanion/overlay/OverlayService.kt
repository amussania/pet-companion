package app.petcompanion.overlay

import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.provider.Settings
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetException
import app.petcompanion.graph
import app.petcompanion.reminders.Notices
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/**
 * Keeps the pet over other apps while the person wants it there. Not exported. Every window is
 * removed when it stops, and it does nothing at all while the screen is off.
 */
class OverlayService : Service() {
    private val scope = MainScope()
    private val screenOn = MutableStateFlow(true)
    private var pet: OverlayPet? = null

    private val screenReceiver =
        object : BroadcastReceiver() {
            override fun onReceive(
                context: Context,
                intent: Intent,
            ) {
                // The first unlock of the day is when the pet says good morning (F-12).
                when (intent.action) {
                    Intent.ACTION_SCREEN_OFF -> screenOn.value = false
                    Intent.ACTION_SCREEN_ON -> screenOn.value = true
                    Intent.ACTION_USER_PRESENT -> scope.launch { graph.pets.send(PetEvent.Unlocked) }
                }
            }
        }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        screenOn.value = getSystemService(PowerManager::class.java).isInteractive
        val screen = IntentFilter(Intent.ACTION_SCREEN_OFF)
        screen.addAction(Intent.ACTION_SCREEN_ON)
        screen.addAction(Intent.ACTION_USER_PRESENT)
        ContextCompat.registerReceiver(this, screenReceiver, screen, ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        if (!goToForeground() || !Settings.canDrawOverlays(this)) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (intent?.action == SEND_HOME) {
            sendHome()
            return START_NOT_STICKY
        }
        if (pet == null) letOut()
        return START_STICKY
    }

    /** False if Android does not allow it right now; the pet then waits until the app is opened. */
    private fun goToForeground(): Boolean {
        val type =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            } else {
                0
            }
        return try {
            ServiceCompat.startForeground(this, Notices.OVERLAY_ID, Notices(this).overlay(graph.pets.card.value), type)
            true
        } catch (_: IllegalStateException) {
            false
        }
    }

    private fun letOut() {
        val shared = graph
        val out = OverlayPet(this, shared, scope, ::sendHome)
        pet = out
        scope.launch {
            try {
                shared.pets.refresh()
            } catch (_: PetException) {
                stopSelf()
                return@launch
            }
            if (shared.settings.onlyPhoneLeft) {
                stopSelf()
                return@launch
            }
            // Keeps the notice right: the pet's name after a restart, and whether it is resting.
            launch { shared.pets.card.collect { goToForeground() } }
            // One pet, one place: while this app is in front, the pet is in its room.
            combine(screenOn, shared.roomVisible) { on, room -> on && !room }.collectLatest { visible ->
                if (!visible) {
                    out.hide()
                } else if (out.show()) {
                    shared.pets.send(PetEvent.Tick)
                    shared.pets.keepLooking()
                } else {
                    stopSelf()
                }
            }
        }
    }

    /** The person sent the pet home: remember that, and stop. */
    private fun sendHome() {
        // On the app's own scope: this service is about to stop.
        val shared = graph
        shared.scope.launch { shared.settings.sentHome() }
        stopSelf()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        pet?.screenChanged()
    }

    override fun onDestroy() {
        unregisterReceiver(screenReceiver)
        pet?.release()
        pet = null
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        /** The notice's "send home" button. */
        const val SEND_HOME = "app.petcompanion.overlay.SEND_HOME"

        /** Lets the pet out, if Android allows it now. */
        fun start(context: Context) {
            try {
                ContextCompat.startForegroundService(context, Intent(context, OverlayService::class.java))
            } catch (_: IllegalStateException) {
                // Not allowed from the background. The pet comes out when the app is next opened.
            }
        }

        /** Takes the pet off other apps. */
        fun stop(context: Context) {
            context.stopService(Intent(context, OverlayService::class.java))
        }
    }
}
