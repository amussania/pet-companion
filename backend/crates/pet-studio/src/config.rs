//! Pet studio configuration. Every limit comes from here (filled from the environment by the api
//! crate), never from code: plan names that include repaints, how many repaints, upload limits and
//! link lifetimes. Nothing here is a price; the likeness check price lives in the store products
//! and backend billing config from M8.

use time::Duration;

/// Settings for the pet studio.
#[derive(Debug, Clone)]
pub struct StudioConfig {
    /// Largest photo accepted, in bytes.
    pub max_photo_bytes: usize,
    /// Most photos kept per pet.
    pub max_photos_per_pet: i64,
    /// Most pets per account that may have a first painting (pet ids come from the device, so
    /// without this a new id would mean another free painting). Deleted paintings still count.
    pub max_pets_painted: i64,
    /// Repaints from the tweak step included with a pet's first painting (F-03: always offer easy
    /// fixes). Adjustments without a repaint are unlimited and never counted.
    pub tweak_repaints_included: i64,
    /// Plan ids whose subscribers may repaint beyond the included tweak repaints
    /// (feature list: repainting sits on Family; AV may change it).
    pub repaint_plans: Vec<String>,
    /// Repaints per account in a rolling 30-day window for those plans.
    pub repaints_per_30_days: i64,
    /// Generation attempts per job before a retry is refused.
    pub max_generation_attempts: i32,
    /// Lifetime of a signed photo or painting link for the owner or an artist.
    pub signed_url_ttl: Duration,
    /// Lifetime of the signed links inside an account export.
    pub export_link_ttl: Duration,
}

impl StudioConfig {
    /// Whether `plan` includes repaints beyond the tweak step's included ones.
    pub fn plan_includes_repaints(&self, plan: &str) -> bool {
        self.repaint_plans.iter().any(|p| p == plan)
    }
}
