//! The first meeting (F-01): the pet stretches out of the picture, looks at the person and does
//! its signature move from the quiz.

use pet_model::{Behaviour, Level, Mode, Traits};
use rules::forever::{first_meeting_may_autoplay, shape_behaviour};

/// The reveal, ready for a shell to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstMeeting {
    /// Home starts on its own. Forever waits for the person to press play (rule 7).
    pub autoplay: bool,
    /// The moves, in order.
    pub moves: [Behaviour; 4],
}

/// The pet's signature move: the clearest quirk from the quiz.
pub const fn signature_move(traits: Traits) -> Behaviour {
    if traits.head_tilt {
        Behaviour::HeadTilt
    } else if traits.favourite_toy.is_some() {
        Behaviour::PlayWithToy
    } else if traits.zoomies_after_dinner || matches!(traits.energy, Level::High) {
        Behaviour::Zoomies
    } else if matches!(traits.affection, Level::High) {
        Behaviour::RollOver
    } else {
        Behaviour::HappyWiggle
    }
}

/// The first meeting for a pet (F-01).
pub fn first_meeting(mode: Mode, traits: Traits) -> FirstMeeting {
    let moves = [
        Behaviour::Stretch,
        Behaviour::EarPerk,
        signature_move(traits),
        Behaviour::Wag,
    ];
    FirstMeeting {
        autoplay: first_meeting_may_autoplay(mode),
        moves: moves.map(|b| shape_behaviour(b, mode)),
    }
}
