//! Small cues that go with a behaviour: a soft vibration (F-14) and when to look again, so an
//! idle pet costs the phone almost nothing.

use crate::input::{Event, Interaction};
use pet_model::Behaviour;

pet_model::named_enum! {
    /// A vibration to play with a behaviour.
    pub enum Haptic {
        /// No vibration.
        Still => "still",
        /// One soft tick.
        Soft => "soft",
        /// A slow, low purr.
        Purr => "purr",
    }
}

/// The vibration for this moment (F-14). Only touch is answered with touch, and never while the
/// device is on do not disturb or the person switched vibration off.
pub const fn haptic_for(event: Event, behaviour: Behaviour, allowed: bool) -> Haptic {
    if !allowed {
        return Haptic::Still;
    }
    match event {
        Event::Interaction(Interaction::Pet) => match behaviour {
            Behaviour::Purr => Haptic::Purr,
            Behaviour::SleepCurled => Haptic::Still,
            _ => Haptic::Soft,
        },
        Event::PickedUp | Event::Dropped => match behaviour {
            Behaviour::SleepCurled => Haptic::Still,
            _ => Haptic::Soft,
        },
        _ => Haptic::Still,
    }
}

/// Seconds until the shell should ask for the next idle behaviour. Long while the pet sleeps,
/// short while something is still going on.
pub const fn next_look_secs(behaviour: Behaviour, away: bool) -> u32 {
    if away {
        return 15 * 60;
    }
    match behaviour {
        Behaviour::SleepCurled => 5 * 60,
        Behaviour::Nap | Behaviour::NapInFavouriteSpot | Behaviour::OddNap => 2 * 60,
        Behaviour::ComicHuff | Behaviour::HeldUp => 3,
        Behaviour::EarPerk
        | Behaviour::HeadTilt
        | Behaviour::HappyWiggle
        | Behaviour::RollOver
        | Behaviour::Purr
        | Behaviour::EatHappily
        | Behaviour::MorningHello
        | Behaviour::HappySpin
        | Behaviour::ShakeOff
        | Behaviour::SoftLanding
        | Behaviour::ChaseBall
        | Behaviour::BringBall
        | Behaviour::BorrowIcon
        | Behaviour::WhistleDash
        | Behaviour::Zoomies => 8,
        Behaviour::IdleSit
        | Behaviour::Wander
        | Behaviour::Stretch
        | Behaviour::Yawn
        | Behaviour::Wag
        | Behaviour::PlayWithToy
        | Behaviour::SulkyTurnAway
        | Behaviour::SitByBowl => 25,
    }
}
