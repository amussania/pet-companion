//! The family service: shared state. Behaviour lives in one file per concern.

use crate::{FamilyConfig, FamilyError};
use pet_accounts::clock::Clock;
use pet_accounts::ports::PlanLookup;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// The family module.
pub struct Family {
    pub(crate) pool: PgPool,
    pub(crate) config: FamilyConfig,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) plans: Arc<dyn PlanLookup>,
}

impl Family {
    /// Builds the service. `plans` tells which plan a circle's owner is on (billing, M8).
    pub fn new(
        pool: PgPool,
        config: FamilyConfig,
        clock: Arc<dyn Clock>,
        plans: Arc<dyn PlanLookup>,
    ) -> Self {
        Self {
            pool,
            config,
            clock,
            plans,
        }
    }

    /// How many people fit in a circle owned by this account today, from its plan and config.
    /// An unknown plan, or one config gives no circle, is refused.
    pub(crate) async fn circle_size(&self, owner: Uuid) -> Result<i64, FamilyError> {
        let plan = self
            .plans
            .plan_of(owner)
            .await
            .map_err(|e| FamilyError::port("plan lookup", e))?;
        match self.config.circle_size(plan.as_deref()) {
            size if size > 0 => Ok(size),
            _ => Err(FamilyError::NotInPlan),
        }
    }
}
