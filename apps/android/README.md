# Android shell

Kotlin + Jetpack Compose. A thin shell: it shows what the shared Rust core returns and holds no pet logic.
M0 shows the `hello_pet()` line from `core/crates/ffi`.

This machine has no Android SDK, so the app is built in CI only (`.github/workflows/ci.yml`, job `android`). The job:

1. builds `libpet_ffi.so` for `arm64-v8a` and `x86_64` with `cargo-ndk` into `app/src/main/jniLibs/` (gitignored)
2. generates the Kotlin bindings with `uniffi-bindgen` into `app/build/generated/uniffi/`
3. runs `gradle ktlintCheck lintDebug assembleDebug`

There is no Gradle wrapper yet. CI pins the Gradle version through `gradle/actions/setup-gradle`.
Add the wrapper when someone with a local Gradle install runs `gradle wrapper`.
