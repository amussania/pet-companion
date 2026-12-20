package app.petcompanion

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import app.petcompanion.core.helloPet

/**
 * Android shell entry point. M0 only: shows the line the shared Rust core returns, proving
 * the core links on Android. No pet logic lives in this shell (CLAUDE.md section 6).
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val line = helloPet()
        setContent {
            MaterialTheme {
                Surface {
                    HelloPetScreen(line)
                }
            }
        }
    }
}

/** Displays the core's line unchanged. */
@Composable
fun HelloPetScreen(line: String) {
    Text(text = line)
}
