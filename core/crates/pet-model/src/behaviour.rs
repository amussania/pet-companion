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
        /// A comic startle: dashing off at the pressure cooker whistle, or shaking itself off
        /// after a drop. Home mode only.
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
        /// Sits by its bowl, a little peckish. A cue to feed it, never a need that harms (F-13).
        SitByBowl => "sit_by_bowl",
        /// Eats happily (F-13).
        EatHappily => "eat_happily",
        /// Purrs while it is petted, for a cat (F-14).
        Purr => "purr",
        /// Curled up asleep for the night, with little snores (F-16).
        SleepCurled => "sleep_curled",
        /// The first unlock of the day: stretches, yawns and greets the person (F-12).
        MorningHello => "morning_hello",
        /// A happy spin, after the person finishes a nudge (F-21).
        HappySpin => "happy_spin",
        /// Held up gently while the person moves it (F-10).
        HeldUp => "held_up",
        /// Lands, shakes itself off and looks around. Home mode only (F-10).
        ShakeOff => "shake_off",
        /// Floats down and settles softly. What Forever mode shows for a drop (F-10, rule 7).
        SoftLanding => "soft_landing",
        /// Runs after the ball (F-17).
        ChaseBall => "chase_ball",
        /// Trots back with the ball (F-17).
        BringBall => "bring_ball",
        /// A nap somewhere unexpected: a little surprise (F-18).
        OddNap => "odd_nap",
        /// Borrows an icon for a second, then puts it back: a little surprise (F-18). The icon is
        /// drawn by the shell; nothing on the device is touched.
        BorrowIcon => "borrow_icon",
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
            | Behaviour::EarPerk
            | Behaviour::SitByBowl
            | Behaviour::Purr
            | Behaviour::SleepCurled
            | Behaviour::HeldUp
            | Behaviour::SoftLanding
            | Behaviour::OddNap => Tone::Calm,
            Behaviour::Wag
            | Behaviour::HappyWiggle
            | Behaviour::RollOver
            | Behaviour::HeadTilt
            | Behaviour::PlayWithToy
            | Behaviour::Zoomies
            | Behaviour::EatHappily
            | Behaviour::MorningHello
            | Behaviour::HappySpin
            | Behaviour::ChaseBall
            | Behaviour::BringBall
            | Behaviour::BorrowIcon => Tone::Playful,
            Behaviour::ComicHuff => Tone::Comic,
            Behaviour::SulkyTurnAway => Tone::Sulk,
            Behaviour::WhistleDash | Behaviour::ShakeOff => Tone::Startle,
        }
    }
}
