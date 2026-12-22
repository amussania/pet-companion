package app.petcompanion.pet

import android.os.Build
import java.lang.ref.Reference

/**
 * Keeps [thing] from being collected until this call. The generated bindings to the Rust core need
 * it, and Android has its own version only from 9 (API 28); this app also runs on 8. The CI step
 * that writes the bindings points them here (.github/workflows/ci.yml).
 */
fun keepAlive(thing: Any) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        Reference.reachabilityFence(thing)
    } else {
        // Taking its lock is a use of the object that cannot be moved or skipped.
        synchronized(thing) { }
    }
}
