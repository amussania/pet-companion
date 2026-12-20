# iPhone shell

Swift + SwiftUI. A thin shell: it shows what the shared Rust core returns and holds no pet logic.
M0 shows the `hello_pet()` line from `core/crates/ffi`. The pet never draws over other apps on iPhone.

This machine has no Mac or Xcode, so the app is built in CI only (`.github/workflows/ci.yml`, job `ios`, `macos-latest`). The job:

1. builds `libpet_ffi.a` for `aarch64-apple-ios` and `aarch64-apple-ios-sim`
2. generates the Swift bindings (`pet_ffi.swift`, `pet_ffiFFI.h`, module map) with `uniffi-bindgen`
3. packs both libraries into `Generated/PetFFI.xcframework` with `xcodebuild -create-xcframework`
4. runs `swift-format lint --strict` on `PetCompanion/`
5. runs `xcodegen generate` from `project.yml`, then `xcodebuild` for the simulator with code signing off

Everything under `Generated/` and the generated `.xcodeproj` is gitignored.
