//! `gamekid-admin`: the GameKid consoles' parent service. See the README.

pub mod api;
pub mod app;
pub mod auth;
pub mod db;
pub mod delivery;
pub mod device;
pub mod ha;
pub mod ids;
pub mod import;
pub mod mqtt;
pub mod report;
pub mod store;
pub mod web;

pub use gamekid_admin_api::format;

use std::sync::Arc;

use axum::Router;

/// The whole HTTP service.
pub fn router(app: Arc<app::App>) -> Router {
    web::routes()
        .merge(device::routes())
        .merge(api::routes())
        .layer(axum::middleware::map_response(web::security_headers))
        .with_state(app)
}
