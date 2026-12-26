//! The export-and-delete sources the service registers with the accounts module (rule 10).
//!
//! `main.rs` and the tests both build the service from this one list, so the table coverage test
//! (`tests/data_coverage.rs`) checks exactly what production runs.

use pet_accounts::AccountData;
use pet_family::FamilyTables;
use pet_studio::StudioTables;
use pet_studio::ports::MediaStore;
use std::sync::Arc;

/// Every other module's [`AccountData`] source. The accounts module adds its own tables itself.
///
/// M3: the pet studio (photos, paintings, likeness checks, review log, artist role). Its export
/// signs download links with `media`, valid for `export_link_ttl`. M5: family
/// (circles, memberships, invites, care). Nudges add theirs here.
pub fn account_data_sources(
    media: Arc<dyn MediaStore>,
    export_link_ttl: time::Duration,
) -> Vec<Arc<dyn AccountData>> {
    vec![
        Arc::new(StudioTables::new(media, export_link_ttl)),
        Arc::new(FamilyTables),
    ]
}
