package app.petcompanion

import android.app.Application
import android.content.Context

/** Holds the app's one set of objects for as long as the process lives. */
class PetApp : Application() {
    /** Everything the screens, the overlay and the reminders share. */
    val graph: AppGraph by lazy { AppGraph(this) }
}

/** The shared objects, from any context of this app. */
val Context.graph: AppGraph
    get() = (applicationContext as PetApp).graph
