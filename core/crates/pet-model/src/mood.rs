//! The pet's mood.
//!
//! Rule 1: there is no mood for illness, injury, hunger or leaving. Neglect only makes the pet
//! sleepy, or in Home mode a little sulky, and any interaction makes it happy again.

crate::named_enum! {
    /// How the pet feels right now. Every variant is a light, safe mood (rule 1).
    pub enum Mood {
        /// Just been with the person.
        Happy => "happy",
        /// Calm and settled.
        Content => "content",
        /// Up for a game.
        Playful => "playful",
        /// Drowsy. Where neglect leads in both modes.
        Sleepy => "sleepy",
        /// A little sulky. Home mode only, after a long time alone; ends at the next interaction.
        Sulky => "sulky",
    }
}
