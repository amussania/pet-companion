//! Personality traits, set from the quirk quiz (F-02) and read by the pet brain.
//!
//! Traits shape which behaviours the pet picks. None of them can describe the pet's health:
//! the model has no field for illness, injury, weight or hunger level (rule 1).

crate::named_enum! {
    /// A three-step intensity used for energy and affection.
    pub enum Level {
        /// Low intensity.
        Low => "low",
        /// Middle intensity, also the value used when a quiz question is skipped.
        Medium => "medium",
        /// High intensity.
        High => "high",
    }
}

crate::named_enum! {
    /// Where the pet likes to sleep (quiz: sleeping spot). Becomes its favourite nap spot.
    pub enum SleepSpot {
        /// Its own bed.
        Bed => "bed",
        /// The sofa.
        Sofa => "sofa",
        /// A sunny spot by the window.
        SunnyWindow => "sunny_window",
        /// On someone's lap.
        Lap => "lap",
        /// Under the table.
        UnderTable => "under_table",
        /// Wherever it lands. Also the value used when the question is skipped.
        Anywhere => "anywhere",
    }
}

crate::named_enum! {
    /// The pet's favourite toy (quiz: favourite toy). Used by play behaviours.
    pub enum Toy {
        /// A ball.
        Ball => "ball",
        /// A rope toy.
        Rope => "rope",
        /// A squeaky toy.
        SqueakyToy => "squeaky_toy",
        /// A sock it is not supposed to have.
        Sock => "sock",
        /// A cardboard box.
        CardboardBox => "cardboard_box",
    }
}

/// The pet's personality, as used by the brain to pick behaviours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Traits {
    /// How bouncy the pet is. Higher energy means more play and zoomies, fewer naps.
    pub energy: Level,
    /// How cuddly the pet is. Higher affection means more roll-overs when petted.
    pub affection: Level,
    /// Favourite nap spot.
    pub sleep_spot: SleepSpot,
    /// Favourite toy, if it has one.
    pub favourite_toy: Option<Toy>,
    /// Tilts its head when called by name.
    pub head_tilt: bool,
    /// Reacts to the pressure cooker whistle. In Home mode a comic dash, in Forever mode only
    /// a curious ear perk (rule 7).
    pub whistle_reaction: bool,
    /// Gets the zoomies after dinner.
    pub zoomies_after_dinner: bool,
}

impl Traits {
    /// Traits used when every quiz question is skipped: middle energy and affection, no quirks.
    pub const NEUTRAL: Traits = Traits {
        energy: Level::Medium,
        affection: Level::Medium,
        sleep_spot: SleepSpot::Anywhere,
        favourite_toy: None,
        head_tilt: false,
        whistle_reaction: false,
        zoomies_after_dinner: false,
    };
}
