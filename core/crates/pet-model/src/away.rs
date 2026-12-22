//! Rest and pause (F-33): free forever, and nothing about the pet changes while it is on.

use crate::time::Timestamp;

crate::named_enum! {
    /// How the pet is away.
    pub enum AwayKind {
        /// The pet sleeps in its favourite spot.
        Rest => "rest",
        /// The pet does not visit the screen at all.
        Pause => "pause",
    }
}

/// A rest or pause in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Away {
    /// Rest or pause.
    pub kind: AwayKind,
    /// When it started, in UTC.
    pub since: Timestamp,
    /// When it ends on its own, or `None` for as long as the person needs.
    pub until: Option<Timestamp>,
}
