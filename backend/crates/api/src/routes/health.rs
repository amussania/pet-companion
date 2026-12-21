//! Liveness check for the load balancer. Touches nothing personal.

use axum::Json;
use serde_json::{Value, json};

/// `GET /healthz`
pub(crate) async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
