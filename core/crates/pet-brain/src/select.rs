//! Picks a behaviour for a mood or an interaction, weighted by traits, with the seeded source.
//!
//! These functions may name Home-only behaviours. Everything they return still passes through
//! `rules::forever::shape_behaviour` in `Brain::step` before it reaches a shell (rule 7).

use crate::input::Interaction;
use crate::rng::SeededRng;
use crate::tuning::{
    BEDTIME_LEAD_MINUTES, DINNER_END_MINUTE, DINNER_START_MINUTE, SETTLE_AT_NIGHT_SECS,
};
use pet_model::{
    Behaviour, Level, LocalMinute, MinuteWindow, Mood, Routine, SleepSpot, Species, Traits,
};

/// Whether the device's local time is in the default dinner window (post-dinner zoomies). The
/// brain itself uses the dinner window of the person's routine.
pub fn in_dinner_window(minute: LocalMinute) -> bool {
    MinuteWindow::new(DINNER_START_MINUTE, DINNER_END_MINUTE).contains(minute)
}

/// What an idle moment depends on besides the mood.
#[derive(Debug, Clone, Copy)]
pub struct IdleContext {
    /// The pet's traits.
    pub traits: Traits,
    /// The local minute.
    pub minute: LocalMinute,
    /// The person's routine.
    pub routine: Routine,
    /// Seconds since the person was last with the pet.
    pub idle_secs: u64,
    /// Whether the pet would like a snack (F-13).
    pub peckish: bool,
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
// dash; Forever mode only ever shows a curious ear perk (rule 7). AV confirmed both on 2026-12-21.
/// Little surprises from the quiz quirks, added to idle candidates when awake.
fn quirk_surprises(ctx: &IdleContext, out: &mut Vec<(Behaviour, u64)>) {
    if ctx.traits.whistle_reaction {
        out.push((Behaviour::WhistleDash, 1));
    }
    if ctx.traits.zoomies_after_dinner && ctx.routine.dinner.contains(ctx.minute) {
        out.push((Behaviour::Zoomies, 4));
    }
}

/// Where this pet likes to nap.
fn nap(traits: Traits) -> Behaviour {
    if traits.sleep_spot == SleepSpot::Anywhere {
        Behaviour::Nap
    } else {
        Behaviour::NapInFavouriteSpot
    }
}

/// An idle behaviour for the current mood (no interaction this step).
pub fn idle(mood: Mood, ctx: &IdleContext, rng: &mut SeededRng) -> Behaviour {
    let traits = ctx.traits;
    let energy = level_weight(traits.energy);
    let mut c: Vec<(Behaviour, u64)> = Vec::with_capacity(10);
    match mood {
        Mood::Sleepy => {
            c.extend([
                (nap(traits), 6),
                (Behaviour::Yawn, 2),
                (Behaviour::Stretch, 1),
            ]);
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
            awake_cues(ctx, &mut c);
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
            awake_cues(ctx, &mut c);
        }
    }
    pick(rng, &c)
}

/// Cues added only while the pet is awake: quirks, a peckish look at the bowl (F-13) and yawns
/// as bedtime comes near (F-16).
fn awake_cues(ctx: &IdleContext, c: &mut Vec<(Behaviour, u64)>) {
    quirk_surprises(ctx, c);
    if ctx.peckish {
        c.push((Behaviour::SitByBowl, 4));
    }
    let bedtime_near = ctx
        .routine
        .sleep
        .is_some_and(|s| s.lead_in(BEDTIME_LEAD_MINUTES).contains(ctx.minute));
    if bedtime_near {
        c.push((Behaviour::Yawn, 8));
    }
}

/// Between bedtime and wake time the pet is curled up asleep, except for a yawn or two just
/// after the person was with it (F-16).
pub fn at_night(ctx: &IdleContext) -> Behaviour {
    if ctx.idle_secs < SETTLE_AT_NIGHT_SECS {
        Behaviour::Yawn
    } else {
        Behaviour::SleepCurled
    }
}

/// An idle moment on do not disturb: the pet keeps still (F-16).
pub fn quiet(mood: Mood, ctx: &IdleContext, rng: &mut SeededRng) -> Behaviour {
    match mood {
        Mood::Sleepy | Mood::Sulky => nap(ctx.traits),
        Mood::Happy | Mood::Content | Mood::Playful => {
            pick(rng, &[(Behaviour::IdleSit, 3), (nap(ctx.traits), 2)])
        }
    }
}

/// A little surprise nobody asked for (F-18). Every candidate is calm or playful, so none can
/// frighten in either mode (rule 7).
pub fn surprise(traits: Traits, rng: &mut SeededRng) -> Behaviour {
    pick(
        rng,
        &[
            (Behaviour::Zoomies, level_weight(traits.energy)),
            (Behaviour::OddNap, 2),
            (Behaviour::BorrowIcon, 2),
        ],
    )
}

/// How the pet answers to its name: its own head tilt, or ears up (F-05).
pub const fn answers_to_name(traits: Traits) -> Behaviour {
    if traits.head_tilt {
        Behaviour::HeadTilt
    } else {
        Behaviour::EarPerk
    }
}

/// The response to an interaction. `reunion` is true when the pet was sleepy, sulky or huffing:
/// it greets the person with a happy wiggle, because it is happy at once (rule 1).
pub fn interaction(
    kind: Interaction,
    reunion: bool,
    peckish: bool,
    traits: Traits,
    species: Species,
    dinner_time: bool,
    rng: &mut SeededRng,
) -> Behaviour {
    if reunion {
        return Behaviour::HappyWiggle;
    }
    match kind {
        Interaction::Pet => {
            let roll = level_weight(traits.affection);
            let glad = match species {
                Species::Dog => Behaviour::Wag,
                Species::Cat => Behaviour::Purr,
            };
            pick(rng, &[(Behaviour::RollOver, roll), (glad, 2)])
        }
        Interaction::Feed => {
            if traits.zoomies_after_dinner && dinner_time {
                Behaviour::Zoomies
            } else if peckish {
                Behaviour::EatHappily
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
        Interaction::CallName => answers_to_name(traits),
    }
}
