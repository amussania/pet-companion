//! F-02: maps quirk quiz answers to traits. Deterministic: the same answers always give the
//! same traits. A skipped question takes the neutral value from `Traits::NEUTRAL`.

use pet_model::{CuddleAnswer, EnergyAnswer, Level, QuizAnswers, Traits};

/// Energy answer to energy level. Skipped: medium.
pub const fn energy_level(answer: Option<EnergyAnswer>) -> Level {
    match answer {
        Some(EnergyAnswer::Couch) => Level::Low,
        Some(EnergyAnswer::Balanced) | None => Level::Medium,
        Some(EnergyAnswer::Bouncy) => Level::High,
    }
}

/// Cuddle answer to affection level. Skipped: medium.
pub const fn affection_level(answer: Option<CuddleAnswer>) -> Level {
    match answer {
        Some(CuddleAnswer::Independent) => Level::Low,
        Some(CuddleAnswer::SomeCuddles) | None => Level::Medium,
        Some(CuddleAnswer::Velcro) => Level::High,
    }
}

/// Maps every quiz answer to the pet's traits (F-02).
///
/// - sleeping spot: favourite nap spot (`nap_in_favourite_spot` when sleepy);
/// - favourite toy: used by `play_with_toy`;
/// - head tilt: `head_tilt` when called by name;
/// - pressure cooker whistle: `whistle_dash` in Home mode, only `ear_perk` in Forever (rule 7);
/// - post-dinner zoomies: `zoomies` after food or idling in the dinner window;
/// - energy and cuddliness: weights for play, naps and roll-overs.
pub fn traits_from_quiz(answers: &QuizAnswers) -> Traits {
    let neutral = Traits::NEUTRAL;
    Traits {
        energy: energy_level(answers.energy),
        affection: affection_level(answers.cuddles),
        sleep_spot: answers.sleeping_spot.unwrap_or(neutral.sleep_spot),
        favourite_toy: answers.favourite_toy.unwrap_or(neutral.favourite_toy),
        head_tilt: answers.head_tilt.unwrap_or(neutral.head_tilt),
        whistle_reaction: answers
            .pressure_cooker_whistle
            .unwrap_or(neutral.whistle_reaction),
        zoomies_after_dinner: answers
            .post_dinner_zoomies
            .unwrap_or(neutral.zoomies_after_dinner),
    }
}
