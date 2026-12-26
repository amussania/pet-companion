//! Shared state handed to every route.

use pet_accounts::Accounts;
use pet_family::Family;
use pet_studio::Studio;
use std::sync::Arc;

/// Application state.
#[derive(Clone)]
pub struct AppState {
    /// The accounts module.
    pub accounts: Arc<Accounts>,
    /// The pet studio module (M3).
    pub studio: Arc<Studio>,
    /// The family module (M5).
    pub family: Arc<Family>,
}
