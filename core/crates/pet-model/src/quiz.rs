//! Quirk quiz answers (F-02). Model only: the questions' wording and screens land in M4.
//!
//! Every question can be skipped, so every answer is an `Option`. The mapping from answers to
//! traits lives in the pet-brain crate (`pet_brain::quiz::traits_from_quiz`).

use crate::traits::{SleepSpot, Toy};

crate::named_enum! {
    /// Quiz: how much energy does the pet have?
    pub enum EnergyAnswer {
        /// Happiest on the couch.
        Couch => "couch",
        /// Some play, some naps.
        Balanced => "balanced",
        /// Never stops.
        Bouncy => "bouncy",
    }
}

crate::named_enum! {
    /// Quiz: how cuddly is the pet?
    pub enum CuddleAnswer {
        /// Likes its own space.
        Independent => "independent",
        /// Cuddles on its own terms.
        SomeCuddles => "some_cuddles",
        /// Follows you everywhere.
        Velcro => "velcro",
    }
}

/// The person's answers to the quirk quiz. `None` means the question was skipped.
///
/// Covers every question named in the ledger's F-02 row: sleeping spot, favourite toy, head
/// tilt, pressure cooker whistle and post-dinner zoomies, plus energy and cuddliness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct QuizAnswers {
    /// How much energy the pet has.
    pub energy: Option<EnergyAnswer>,
    /// How cuddly the pet is.
    pub cuddles: Option<CuddleAnswer>,
    /// Where it likes to sleep.
    pub sleeping_spot: Option<SleepSpot>,
    /// Its favourite toy. `Some(None)` means the person said it has no favourite toy.
    pub favourite_toy: Option<Option<Toy>>,
    /// Does it tilt its head when you call it?
    pub head_tilt: Option<bool>,
    /// Does it react to the pressure cooker whistle?
    pub pressure_cooker_whistle: Option<bool>,
    /// Does it get the zoomies after dinner?
    pub post_dinner_zoomies: Option<bool>,
}
