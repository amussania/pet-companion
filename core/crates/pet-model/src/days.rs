//! Days together (F-19, rule 2).
//!
//! A count of distinct local days with any interaction. Missed days are simply not added. The
//! type has no way to lower the count: the only operations are reading it and merging with a
//! newer observation, which keeps the larger value.

/// The number of days the person has spent with the pet. Never goes down (rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct DaysTogether(u32);

impl DaysTogether {
    /// Zero days: a pet that has just been met.
    pub const ZERO: DaysTogether = DaysTogether(0);

    /// Wraps a count read from storage.
    pub const fn from_count(count: u32) -> Self {
        Self(count)
    }

    /// The number of days.
    pub const fn count(self) -> u32 {
        self.0
    }

    /// Merges a newer observation, keeping the larger count, so the value never drops (rule 2).
    #[must_use]
    pub fn merged_with(self, observed: DaysTogether) -> Self {
        Self(self.0.max(observed.0))
    }
}
