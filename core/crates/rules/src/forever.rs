//! Rule 7: Forever mode never shows the pet hurt, scared or in distress.
//!
//! The model has no behaviour of that kind at all. On top of that, Forever mode allows only the
//! calm, playful and comic tones: no sulk and no startle. Every behaviour the brain outputs goes
//! through `shape_behaviour`, the single choke point, which swaps a Home-only behaviour for a
//! gentle one. Its match lists every behaviour with no wildcard, so a new behaviour cannot be
//! added without deciding what Forever mode shows instead.

use crate::error::RuleViolation;
use pet_model::{Behaviour, Mode, Mood, Tone};

/// Whether a tone may be shown in `mode`. Home allows every tone; Forever only calm, playful
/// and comic (rule 7: the five-tap grumble stays a comic huff).
pub const fn tone_permitted(tone: Tone, mode: Mode) -> bool {
    match mode {
        Mode::Home => true,
        Mode::Forever => match tone {
            Tone::Calm | Tone::Playful | Tone::Comic => true,
            Tone::Sulk | Tone::Startle => false,
        },
    }
}

/// Whether `behaviour` may be shown in `mode` (rule 7).
pub const fn behaviour_permitted(behaviour: Behaviour, mode: Mode) -> bool {
    tone_permitted(behaviour.tone(), mode)
}

/// Checks `behaviour` against rule 7 for `mode`.
pub fn check_behaviour(behaviour: Behaviour, mode: Mode) -> Result<(), RuleViolation> {
    if behaviour_permitted(behaviour, mode) {
        Ok(())
    } else {
        Err(RuleViolation::NotAllowedInForever {
            behaviour: behaviour.code(),
        })
    }
}

/// The behaviour to show in `mode`. Home: unchanged. Forever: a Home-only behaviour is swapped
/// for a gentle one (rule 7). The match is exhaustive on purpose: no wildcard arm.
pub const fn shape_behaviour(behaviour: Behaviour, mode: Mode) -> Behaviour {
    match mode {
        Mode::Home => behaviour,
        Mode::Forever => match behaviour {
            // The pressure cooker whistle: curious ears, never a dash away.
            Behaviour::WhistleDash => Behaviour::EarPerk,
            // No sulky body language in Forever mode; it just sits quietly.
            Behaviour::SulkyTurnAway => Behaviour::IdleSit,
            // A drop floats down and settles: never a bump or a tumble (F-10).
            Behaviour::ShakeOff => Behaviour::SoftLanding,
            Behaviour::IdleSit
            | Behaviour::Wander
            | Behaviour::Stretch
            | Behaviour::Yawn
            | Behaviour::Nap
            | Behaviour::NapInFavouriteSpot
            | Behaviour::Wag
            | Behaviour::HappyWiggle
            | Behaviour::RollOver
            | Behaviour::HeadTilt
            | Behaviour::EarPerk
            | Behaviour::PlayWithToy
            | Behaviour::Zoomies
            | Behaviour::ComicHuff
            | Behaviour::SitByBowl
            | Behaviour::EatHappily
            | Behaviour::Purr
            | Behaviour::SleepCurled
            | Behaviour::MorningHello
            | Behaviour::HappySpin
            | Behaviour::HeldUp
            | Behaviour::SoftLanding
            | Behaviour::ChaseBall
            | Behaviour::BringBall
            | Behaviour::OddNap
            | Behaviour::BorrowIcon => behaviour,
        },
    }
}

/// The mood to hold in `mode`. Forever mode never holds the sulky mood: it becomes sleepy.
pub const fn shape_mood(mood: Mood, mode: Mode) -> Mood {
    match mode {
        Mode::Home => mood,
        Mode::Forever => match mood {
            Mood::Sulky => Mood::Sleepy,
            Mood::Happy | Mood::Content | Mood::Playful | Mood::Sleepy => mood,
        },
    }
}

/// Whether `mood` may be held in `mode`.
pub const fn mood_permitted(mood: Mood, mode: Mode) -> bool {
    !matches!((mode, mood), (Mode::Forever, Mood::Sulky))
}

/// Whether the first meeting may start on its own (F-01). In Forever mode the person presses
/// play when they are ready; it never starts by itself (rule 7).
pub const fn first_meeting_may_autoplay(mode: Mode) -> bool {
    match mode {
        Mode::Home => true,
        Mode::Forever => false,
    }
}
