package app.petcompanion.reminders

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.petcompanion.AppGraph
import app.petcompanion.core.PetEvent
import app.petcompanion.core.PetException
import app.petcompanion.graph
import app.petcompanion.mayNotify
import kotlinx.coroutines.launch

/** Runs [work] and tells Android when this receiver is finished. */
private fun BroadcastReceiver.finishLater(
    graph: AppGraph,
    work: suspend () -> Unit,
) {
    val pending = goAsync()
    graph.scope.launch {
        try {
            work()
        } catch (_: PetException) {
            // Nothing to show: the pet is simply quiet until the app is opened.
        } finally {
            pending.finish()
        }
    }
}

/** Brings a reminder when the core says one is due (F-20), and hears "Done" (F-21). Not exported. */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val graph = context.graph
        when (intent.action) {
            CHECK -> finishLater(graph) { check(context, graph) }
            DONE -> finishLater(graph) { done(context, graph) }
        }
    }

    private suspend fun check(
        context: Context,
        graph: AppGraph,
    ) {
        if (graph.settings.onlyPhoneLeft) return
        val card = graph.pets.refresh()
        // Claiming counts it, so never claim one nobody could see.
        if (card != null && mayNotify(context)) {
            val reminder = graph.pets.ask { core, now -> core.claimReminder(now) }
            if (reminder != null) Notices(context).remind(card, reminder)
        }
        graph.reminders.plan()
    }

    private suspend fun done(
        context: Context,
        graph: AppGraph,
    ) {
        val notices = Notices(context)
        notices.clearReminder()
        if (graph.settings.onlyPhoneLeft) return
        val card = graph.pets.refresh() ?: return
        graph.pets.send(PetEvent.NudgeDone)
        notices.thank(card)
    }

    companion object {
        /** Time to ask the core. */
        const val CHECK = "app.petcompanion.reminders.CHECK"

        /** The person did it. */
        const val DONE = "app.petcompanion.reminders.DONE"
    }
}

/** After a restart or an update: plans reminders again and brings the pet back if it was out. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val known = intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
        if (!known) return
        val graph = context.graph
        finishLater(graph) {
            if (graph.settings.onlyPhoneLeft) {
                // The person asked for everything to go. Finish that, and bring nothing back.
                graph.settings.finishErasing()
            } else if (graph.pets.refresh() != null) {
                graph.reminders.plan()
                graph.settings.resumeOverlay()
            }
        }
    }
}
