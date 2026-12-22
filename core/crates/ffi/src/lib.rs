//! UniFFI facade over the pet core: the only crate the apps link (CLAUDE.md sections 3 and 5).
//!
//! `PetCore` is the one object a shell holds: it keeps the pet's brain and its store together
//! behind a lock and forwards to pet-model, pet-brain, rules and store. No pet logic lives here
//! and none may live in a shell. Shells pass in what only the platform knows (the time, the time
//! zone, do not disturb, what the person did) and get back names: a behaviour, a place on
//! screen, a copy key. Nothing exported here may panic across the FFI boundary: every function
//! is infallible or returns a typed error.

uniffi::setup_scaffolding!();

mod care_settings;
mod companion;
mod error;
mod export;
mod quiz;
mod records;

pub use care_settings::CareSettings;
pub use companion::{PetCore, erase_data_dir};
pub use error::PetError;
pub use quiz::{QuizAnswer, QuizQuestion, quiz_questions};
pub use records::{
    AwayInfo, FirstMeetingPlan, Moment, NewPet, PetCard, PetEvent, PetMode, PetReminder, PetView,
    treats,
};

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
