//! Shared state handed to every route.

use pet_accounts::Accounts;
use std::sync::Arc;

/// Application state.
#[derive(Clone)]
pub struct AppState {
    /// The accounts module.
    pub accounts: Arc<Accounts>,
}
