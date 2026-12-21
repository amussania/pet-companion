//! Behaviours the brain outputs. Each code is the state name the Rive state machine plays.
//!
//! Rule 1: no behaviour shows illness, injury, hunger pangs or the pet leaving for good.
//! Rule 7: behaviours carry a `Tone`; the rules crate decides which tones Forever mode allows.

crate::named_enum! {
    /// The emotional colour of a behaviour, used to enforce rule 7 in Forever mode.
    pub enum Tone {
        /// Quiet and settled: sitting, napping, stretching.
        Calm => "calm",
        /// Happy and active: wagging, playing, zoomies.
        Playful => "playful",
        /// A comic huff. The five-tap grumble lives here (rule 7: comic, nothing more).
        Comic => "comic",
        /// Mildly sulky body language. Home mode only.
        Sulk => "sulk",
        /// A comic startle, such as dashing off at the pressure cooker whistle. Home mode only.
        Startle => "startle",
    }
}

crate::named_enum! {
    /// Something the pet does on screen. The code is the animation state name.
    pub enum Behaviour {
        /// Sitting and looking around.
        IdleSit => "idle_sit",
        /// Pottering about the screen.
        Wander => "wander",
        /// A big stretch.
        Stretch => "stretch",
        /// A yawn.
        Yawn => "yawn",
        /// Curling up for a nap where it is.
        Nap => "nap",
        /// Curling up in its favourite spot from the quiz.
        NapInFavouriteSpot => "nap_in_favourite_spot",
        /// Tail wag.
        Wag => "wag",
        /// A happy wiggle, for food and greetings.
        HappyWiggle => "happy_wiggle",
        /// Rolls over for a belly rub.
        RollOver => "roll_over",
        /// Tilts its head at its name.
        HeadTilt => "head_tilt",
        /// Ears perk up, curious.
        EarPerk => "ear_perk",
        /// Plays with its favourite toy.
        PlayWithToy => "play_with_toy",
        /// Runs laps.
        Zoomies => "zoomies",
        /// The five-tap grumble: a comic huff and a turned back (F-15, rule 7).
        ComicHuff => "comic_huff",
        /// Turns away with a small sulky flop. Home mode only.
        SulkyTurnAway => "sulky_turn_away",
        /// Dashes off at the pressure cooker whistle, comically. Home mode only.
        WhistleDash => "whistle_dash",
    }
}

impl Behaviour {
    /// The tone of this behaviour. Exhaustive, so a new behaviour must be given a tone.
    pub const fn tone(self) -> Tone {
        match self {
            Behaviour::IdleSit
            | Behaviour::Wander
            | Behaviour::Stretch
            | Behaviour::Yawn
            | Behaviour::Nap
            | Behaviour::NapInFavouriteSpot
            | Behaviour::EarPerk => Tone::Calm,
            Behaviour::Wag
            | Behaviour::HappyWiggle
            | Behaviour::RollOver
            | Behaviour::HeadTilt
            | Behaviour::PlayWithToy
            | Behaviour::Zoomies => Tone::Playful,
            Behaviour::ComicHuff => Tone::Comic,
            Behaviour::SulkyTurnAway => Tone::Sulk,
            Behaviour::WhistleDash => Tone::Startle,
        }
    }
}
