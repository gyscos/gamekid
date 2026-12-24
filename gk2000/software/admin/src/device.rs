//! The console API (PROTOCOL.md): `GET /api/device/config` (long-poll) and
//! `POST /api/device/segments`, `PUT /api/device/catalog`, with a console token.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{FromRequestParts, Query, State};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use gamekid_core::{Catalog, Document, SegmentsRequest, SegmentsResponse, UnknownCartridge};
use serde::Deserialize;
use tokio::time::Instant;

use crate::app::{App, AppError, Change};
use crate::{auth, report};
use crate::store::{DeviceId, EditError, Enrolled, Store};

/// Longest hold of a config long-poll.
const MAX_WAIT_S: u64 = 60;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/device/config", get(config))
        .route("/api/device/segments", post(segments))
        .route("/api/device/catalog", put(catalog))
}

/// A request from an authenticated console (its contact is recorded).
pub struct Console(pub DeviceId);

impl FromRequestParts<Arc<App>> for Console {
    type Rejection = Response;

    fn from_request_parts(
        parts: &mut Parts,
        app: &Arc<App>,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        std::future::ready(Self::from_headers(parts, app))
    }
}

impl Console {
    fn from_headers(parts: &Parts, app: &App) -> Result<Self, Response> {
        let token = auth::bearer_token(&parts.headers);
        let device_time = parts
            .headers
            .get("x-device-time")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<f64>().ok())
            .filter(|time| time.is_finite());
        let Some(token) = token else { return Err(StatusCode::UNAUTHORIZED.into_response()) };
        match app.authenticate_device(token, device_time) {
            Ok(Some(device)) => Ok(Self(device)),
            Ok(None) => Err(StatusCode::UNAUTHORIZED.into_response()),
            Err(error) => Err(internal(&error)),
        }
    }
}

fn internal(error: &AppError) -> Response {
    tracing::error!("{error}");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

#[derive(Debug, Deserialize)]
struct ConfigQuery {
    rev: Option<u64>,
    /// Seconds.
    wait: Option<u64>,
}

/// The document for this console, or its rev for a cheap comparison.
fn current(app: &App, device: &DeviceId) -> Result<u64, AppError> {
    Ok(app.store().device_rev(device, app.now())?)
}

fn document(app: &App, device: &DeviceId) -> Result<Document, AppError> {
    Ok(app.store().document_for(device, app.now())?)
}

async fn config(
    State(app): State<Arc<App>>,
    Console(device): Console,
    Query(query): Query<ConfigQuery>,
) -> Response {
    let mut changes = app.subscribe();
    let known = match (query.rev, current(&app, &device)) {
        (_, Err(error)) => return internal(&error),
        (Some(known), Ok(rev)) if known == rev => known,
        _ => return reply_document(&app, &device),
    };
    let deadline = Instant::now() + Duration::from_secs(query.wait.unwrap_or(0).min(MAX_WAIT_S));
    loop {
        if tokio::time::timeout_at(deadline, changes.changed()).await.is_err() {
            return StatusCode::NO_CONTENT.into_response();
        }
        match current(&app, &device) {
            Ok(rev) if rev == known => {}
            Ok(_) => return reply_document(&app, &device),
            Err(error) => return internal(&error),
        }
    }
}

fn reply_document(app: &App, device: &DeviceId) -> Response {
    match document(app, device) {
        Ok(document) => Json(document).into_response(),
        Err(error) => internal(&error),
    }
}

async fn catalog(State(app): State<Arc<App>>, Console(device): Console, Json(catalog): Json<Catalog>) -> Response {
    match app.store().set_catalog(&device, &catalog) {
        Ok(()) => {
            tracing::info!("console {device}: catalog of {} games", catalog.games.len());
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => internal(&error.into()),
    }
}

async fn segments(
    State(app): State<Arc<App>>,
    Console(device): Console,
    Json(request): Json<SegmentsRequest>,
) -> Response {
    match store_segments(&app, &device, &request) {
        Ok(response) => Json(response).into_response(),
        Err(error) => internal(&error),
    }
}

/// Gives the cartridge to the player who waits for one, if any. A refused edit ends the wait (logged)
/// but not the request, so that the console's segments still go in.
fn enrol(store: &mut Store, device: &DeviceId, unknown: &UnknownCartridge, now: f64) -> Result<Option<Enrolled>, AppError> {
    match store.enrol(device, unknown, now) {
        Ok(enrolled) => Ok(enrolled),
        Err(EditError::Db(error)) => Err(error.into()),
        Err(error) => {
            tracing::warn!("giving cartridge {} to the waiting player: {error}", unknown.uid);
            Ok(None)
        }
    }
}

fn store_segments(app: &App, device: &DeviceId, request: &SegmentsRequest) -> Result<SegmentsResponse, AppError> {
    let now = app.now();
    let (upsert, enrolled, catalog_hash) = {
        let mut store = app.store();
        let upsert = store.upsert_segments(device, &request.epoch, &request.segments, now)?;
        store.record_status(device, now, request.status.as_ref(), request.unknown_cartridge.as_ref())?;
        let enrolled = match &request.unknown_cartridge {
            Some(unknown) => enrol(&mut store, device, unknown, now)?,
            None => None,
        };
        (upsert, enrolled, store.catalog_hash(device)?)
    };
    if let Some(enrolled) = enrolled {
        tracing::info!("cartridge {} given to {}", enrolled.uid, enrolled.player_id);
        app.changed(Change::Configuration);
    }
    report::amend_after_play(app, device, &upsert.changed_starts)?;
    app.changed(Change::Play);
    Ok(SegmentsResponse { acked_seq: upsert.acked_seq, catalog_hash: Some(catalog_hash) })
}
