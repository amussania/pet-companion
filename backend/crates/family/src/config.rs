//! Family configuration. Every limit comes from here (filled from the environment by the api
//! crate), never from code. Nothing here is a price.

/// Settings for the family module.
#[derive(Debug, Clone, Default)]
pub struct FamilyConfig {
    /// Plan id and how many people, the owner included, may share one pet on it. A plan that is
    /// not listed has no circle, and the default lists none, so a deployment that sets nothing
    /// gives no one a circle (fails closed).
    pub circle_sizes: Vec<(String, i64)>,
}

impl FamilyConfig {
    /// How many people fit in a circle whose owner is on `plan`; 0 when the plan is unknown or
    /// has no circle.
    pub fn circle_size(&self, plan: Option<&str>) -> i64 {
        plan.and_then(|p| self.circle_sizes.iter().find(|(id, _)| id == p))
            .map_or(0, |(_, size)| *size)
    }
}
