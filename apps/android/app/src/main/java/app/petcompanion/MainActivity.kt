package app.petcompanion

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.mutableIntStateOf
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.petcompanion.flow.Screen
import app.petcompanion.ui.PetScreens
import app.petcompanion.ui.PetTheme
import kotlinx.coroutines.launch

/**
 * The app's one window. No pet logic lives in this shell (CLAUDE.md section 6): it draws what
 * the shared Rust core returns.
 */
class MainActivity : ComponentActivity() {
    /** Counts returns to the app, so a screen can look again after a visit to Android's settings. */
    private val returns = mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (graph.ui.now.screen == Screen.Loading) graph.model.start()
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) { graph.pets.keepLooking() }
        }
        setContent {
            PetTheme {
                PetScreens(graph, returns.intValue)
            }
        }
    }

    override fun onStart() {
        super.onStart()
        graph.roomVisible.value = true
        lifecycleScope.launch { graph.model.cameToFront() }
    }

    override fun onResume() {
        super.onResume()
        returns.intValue += 1
    }

    override fun onStop() {
        graph.roomVisible.value = false
        super.onStop()
    }
}
