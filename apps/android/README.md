# Android shell

Kotlin + Jetpack Compose. A thin shell: it draws, asks Android for permissions and talks to our backend.
Every decision about the pet comes from the shared Rust core (`core/crates/ffi`, `PetCore`).

| Package | What it does |
| --- | --- |
| `pet` | The one way to the Rust core (`PetHost`), copy lines, vibration |
| `anim` | `PetAnimator`, the only drawing interface, the stand-in sprite and the cut-out puppet (docs/adr/0003, docs/adr/0004) |
| `stage` | Touches, walking and the ball, shared by the room and the overlay |
| `overlay` | The pet over other apps: a foreground service and small windows |
| `reminders` | One loose alarm, the notifications and the receivers |
| `flow` | What happens on each screen, tested without a phone |
| `ui` | The Compose screens |
| `net`, `session` | The backend client (HTTPS only) and the encrypted session token |

## Text

All text lives in `docs/copy/strings.<lang>.json`. After changing it run:

```
node tools/gen-android-strings.js
```

CI runs the same script with `--check`.

## The backend's address

Set it when building: `gradle assembleDebug -PpetApiBaseUrl=https://...`. There is no default yet, and only
`https` works. Without an address the app says it cannot connect. It never holds a key or a secret.

## Building

This machine has no Android SDK, so the app is built in CI only (`.github/workflows/ci.yml`, job `android`). The job:

1. checks the generated strings
2. builds `libpet_ffi.so` for `arm64-v8a` and `x86_64` with `cargo-ndk` into `app/src/main/jniLibs/` (gitignored)
3. generates the Kotlin bindings with `uniffi-bindgen` into `app/build/generated/uniffi/`
4. points one call in those bindings at `pet/KeepAlive.kt`, because Android has its own version only from 9
5. runs `gradle ktlintCheck lintDebug testDebugUnitTest assembleDebug`

There is no Gradle wrapper yet. CI pins the Gradle version through `gradle/actions/setup-gradle`.
Add the wrapper when someone with a local Gradle install runs `gradle wrapper`.
