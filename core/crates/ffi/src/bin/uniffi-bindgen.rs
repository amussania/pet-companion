//! UniFFI binding generator (Kotlin, Swift). Built only with `--features cli`, used by CI
//! to generate the app bindings from the compiled library. Never shipped in an app.

fn main() {
    uniffi::uniffi_bindgen_main()
}
