//! Family configuration. Every limit comes from here (filled from the environment by the api
//! crate), never from code. Nothing here is a price.

use time::Duration;

/// Settings for the family module.
#[derive(Debug, Clone)]
pub struct FamilyConfig {
    /// Plan id and how many people, the owner included, may share one pet on it. A plan that is
    /// not listed has no circle, so an empty list gives no one a circle (fails closed).
    pub circle_sizes: Vec<(String, i64)>,
    /// How long an invite waits for an answer, and an answer for the owner's yes.
    pub invite_ttl: Duration,
    /// Most feed lines one person adds to a circle in 24 hours.
    pub care_lines_per_day: i64,
    /// Most lines a feed is read with.
    pub feed_lines: i64,
}

impl FamilyConfig {
    /// How many people fit in a circle whose owner is on `plan`; 0 when the plan is unknown or
    /// has no circle.
    pub fn circle_size(&self, plan: Option<&str>) -> i64 {
        plan.and_then(|p| self.circle_sizes.iter().find(|(id, _)| id == p))
            .map_or(0, |(_, size)| *size)
    }
}
