// Android shell for the pet companion app (CLAUDE.md section 3). Plugin versions are pinned here.
plugins {
    id("com.android.application") version "8.7.3" apply false
    id("org.jetbrains.kotlin.android") version "2.1.0" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.1.0" apply false
    id("org.jlleitschuh.gradle.ktlint") version "12.1.2" apply false
    // Firebase Cloud Messaging (M5, F-25): reads google-services.json, which is never committed
    // (CI writes it from a secret). Version read from Google's Maven metadata on 2026-12-26.
    id("com.google.gms.google-services") version "4.6.0" apply false
}
