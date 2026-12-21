//! Plan identifiers.
//!
//! Only the IDs live here. Prices, currencies and plan limits are never in code: they come from
//! the store products and from backend config (CLAUDE.md s1, rule 4). The entitlement record
//! that maps purchases to a plan is X-05 (M8).

crate::named_enum! {
    /// A subscription plan, by its ID.
    pub enum Plan {
        /// The free basics: rest, pause and gentle support forever, plus the preview.
        Free => "free",
        /// The Companion plan.
        Companion => "companion",
        /// The Family plan.
        Family => "family",
        /// The Forever and Smart plan.
        ForeverSmart => "forever_smart",
    }
}
