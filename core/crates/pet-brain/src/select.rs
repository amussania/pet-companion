//! Picks a behaviour for a mood or an interaction, weighted by traits, with the seeded source.
//!
//! These functions may name Home-only behaviours. Everything they return still passes through
//! `rules::forever::shape_behaviour` in `Brain::step` before it reaches a shell (rule 7).

use crate::input::Interaction;
use crate::rng::SeededRng;
use crate::tuning::{DINNER_END_MINUTE, DINNER_START_MINUTE};
use pet_model::{Behaviour, Level, LocalMinute, Mood, SleepSpot, Traits};

/// Whether the device's local time is in the dinner window (post-dinner zoomies).
pub fn in_dinner_window(minute: LocalMinute) -> bool {
    (DINNER_START_MINUTE..DINNER_END_MINUTE).contains(&minute.get())
}

const fn level_weight(level: Level) -> u64 {
    match level {
        Level::Low => 1,
        Level::Medium => 2,
        Level::High => 4,
    }
}

/// Picks one behaviour from weighted candidates. Zero weights are never picked.
fn pick(rng: &mut SeededRng, candidates: &[(Behaviour, u64)]) -> Behaviour {
    let total: u64 = candidates.iter().map(|(_, w)| *w).sum();
    let mut roll = rng.below(total);
    for &(behaviour, weight) in candidates {
        if roll < weight {
            return behaviour;
        }
        roll -= weight;
    }
    Behaviour::IdleSit
}

// QC-NOTE: the quiz's pressure cooker whistle is a fear quirk. Home mode plays it as a comic
// dash; Forever mode only ever shows a curious ear perk (rule 7). Asked AV to confirm both.
/// Little surprises from the quiz quirks, added to idle candidates when awake.
fn quirk_surprises(traits: Traits, minute: LocalMinute, out: &mut Vec<(Behaviour, u64)>) {
    if traits.whistle_reaction {
        out.push((Behaviour::WhistleDash, 1));
    }
    if traits.zoomies_after_dinner && in_dinner_window(minute) {
        out.push((Behaviour::Zoomies, 4));
    }
}

/// An idle behaviour for the current mood (no interaction this step).
pub fn idle(mood: Mood, traits: Traits, minute: LocalMinute, rng: &mut SeededRng) -> Behaviour {
    let energy = level_weight(traits.energy);
    let mut c: Vec<(Behaviour, u64)> = Vec::with_capacity(8);
    match mood {
        Mood::Sleepy => {
            let spot = if traits.sleep_spot == SleepSpot::Anywhere {
                Behaviour::Nap
            } else {
                Behaviour::NapInFavouriteSpot
            };
            c.extend([(spot, 6), (Behaviour::Yawn, 2), (Behaviour::Stretch, 1)]);
        }
        Mood::Sulky => {
            c.extend([
                (Behaviour::SulkyTurnAway, 3),
                (Behaviour::IdleSit, 2),
                (Behaviour::Yawn, 1),
            ]);
        }
        Mood::Content => {
            c.extend([
                (Behaviour::IdleSit, 4),
                (Behaviour::Wander, energy),
                (Behaviour::Stretch, 2),
            ]);
            quirk_surprises(traits, minute, &mut c);
        }
        Mood::Happy | Mood::Playful => {
            c.extend([
                (Behaviour::Wag, 3),
                (Behaviour::Wander, energy),
                (Behaviour::IdleSit, 1),
            ]);
            if traits.favourite_toy.is_some() {
                c.push((Behaviour::PlayWithToy, energy));
            }
            if traits.energy == Level::High {
                c.push((Behaviour::Zoomies, 1));
            }
            quirk_surprises(traits, minute, &mut c);
        }
    }
    pick(rng, &c)
}

/// The response to an interaction. `reunion` is true when the pet was sleepy or sulky: it
/// greets the person with a happy wiggle, because it is happy as soon as they return (rule 1).
pub fn interaction(
    kind: Interaction,
    reunion: bool,
    traits: Traits,
    minute: LocalMinute,
    rng: &mut SeededRng,
) -> Behaviour {
    if reunion {
        return Behaviour::HappyWiggle;
    }
    match kind {
        Interaction::Pet => {
            let roll = level_weight(traits.affection);
            pick(rng, &[(Behaviour::RollOver, roll), (Behaviour::Wag, 2)])
        }
        Interaction::Feed => {
            if traits.zoomies_after_dinner && in_dinner_window(minute) {
                Behaviour::Zoomies
            } else {
                Behaviour::HappyWiggle
            }
        }
        Interaction::Play => {
            if traits.favourite_toy.is_some() {
                Behaviour::PlayWithToy
            } else if traits.energy == Level::High {
                Behaviour::Zoomies
            } else {
                Behaviour::Wag
            }
        }
        Interaction::CallName => {
            if traits.head_tilt {
                Behaviour::HeadTilt
            } else {
                Behaviour::EarPerk
            }
        }
    }
}
