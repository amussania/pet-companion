//! UniFFI facade over the pet core: the only crate the apps link (CLAUDE.md sections 3 and 5).
//!
//! M0 exposes a single smoke-test call so each app can prove the Rust core is linked.
//! No pet logic lives here. From M1 this crate forwards to pet-model, pet-brain, rules and
//! store, and keeps the exported surface small. Nothing exported here may panic across the
//! FFI boundary: every function is infallible or returns a typed error.

uniffi::setup_scaffolding!();

mod copy {
    include!(concat!(env!("OUT_DIR"), "/copy.rs"));
}

/// Returns the "hello pet" line every app shows in M0, proving the shared Rust core is linked.
///
/// The text is copy line `dev.hello_pet` from `docs/copy/strings.en.json`, read at build
/// time by `build.rs`, so no user-facing text is written inline (CLAUDE.md section 6).
/// No section 2 hard rule applies yet; this function holds no pet state.
#[uniffi::export]
pub fn hello_pet() -> String {
    copy::HELLO_PET.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_pet_is_not_empty() {
        assert!(!hello_pet().trim().is_empty());
    }

    #[test]
    fn hello_pet_returns_the_build_time_copy_line() {
        assert_eq!(hello_pet(), copy::HELLO_PET);
    }

    #[test]
    fn hello_pet_is_stable_across_calls() {
        assert_eq!(hello_pet(), hello_pet());
    }
}
