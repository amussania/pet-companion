//! The export-and-delete sources the service registers with the accounts module (rule 10).
//!
//! `main.rs` and the tests both build the service from this one list, so the table coverage test
//! (`tests/data_coverage.rs`) checks exactly what production runs.

use pet_accounts::AccountData;
use std::sync::Arc;

/// Every other module's [`AccountData`] source. The accounts module adds its own tables itself.
///
/// Empty in M2: only the accounts module stores data. Pet studio (M3), family and nudges (M5)
/// add theirs here.
pub fn account_data_sources() -> Vec<Arc<dyn AccountData>> {
    Vec::new()
}
