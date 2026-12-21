//! Home and Forever mode (X-04).
//!
//! Home mode is for a pet that is alive, Forever mode for a pet that has passed away. The mode
//! is always chosen explicitly by the person: `Mode` has no `Default`, every constructor that
//! builds a `Pet` takes one, and `Mode::from_code` rejects anything it does not know.

crate::named_enum! {
    /// Which of the two modes a pet lives in. Chosen by the person, never defaulted (X-04).
    pub enum Mode {
        /// The pet is alive. Playful, full-volume tone.
        Home => "home",
        /// The pet has passed away. Same pet, gentler tone (rules 7 and 8).
        Forever => "forever",
    }
}
