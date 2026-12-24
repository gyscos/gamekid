//! The parents' JSON API (`/api/admin/...`, see `ADMIN_API.md`): what the admin page does, for other
//! front ends such as the terminal UI. `POST /api/admin/login` with the parents' password opens a
//! login session, the same kind as the page's cookie; its token goes in `Authorization: Bearer`.
//! Browsers never send that header by themselves, so the API needs no CSRF token.

use std::sync::Arc;

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use gamekid_admin_api::{
    Assignment, ConsoleList, ConsoleToken, CreatedPlayer, Credentials, Dashboard, Epoch, ErrorBody, FullReport, GameEdits,
    GameList, HISTORY_DAYS, History, MAX_HISTORY_DAYS, NewConsole, NewPlayer, ReportList, ReportSummary, SeenCartridge, Session, Settings,
};
use gamekid_core::{CartridgeUid, PlayerId};
use serde::Deserialize;

use crate::app::{App, AppError, Change, Login};
use crate::auth;
use crate::store::{DeviceId, DeviceRow, EditError, NewToken, PlayerFields, PlaySettings, StoredReport, WaitState};

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/admin/login", post(login))
        .route("/api/admin/logout", post(logout))
        .route("/api/admin/dashboard", get(dashboard))
        .route("/api/admin/players", post(create_player))
        .route("/api/admin/players/{id}", put(update_player).delete(remove_player))
        .route("/api/admin/players/{id}/reset", post(reset_player))
        .route("/api/admin/players/{id}/wait", post(start_wait))
        .route("/api/admin/wait", get(wait).delete(stop_wait))
        .route("/api/admin/cartridges", post(assign_cartridge))
        .route("/api/admin/cartridges/{uid}", axum::routing::delete(unassign_cartridge))
        .route("/api/admin/consoles", get(consoles).post(create_console))
        .route("/api/admin/consoles/{id}/token", post(renew_token).delete(revoke_console))
        .route("/api/admin/games", get(games).put(edit_games))
        .route("/api/admin/history", get(history))
        .route("/api/admin/reports", get(reports))
        .route("/api/admin/reports/{id}", get(report))
        .route("/api/admin/settings", get(settings).put(update_settings))
}

// --- Errors ---

/// An error answer: its status, and a message for the parents (JSON [`ErrorBody`]).
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self { status, message: message.into() }
    }

    /// A failure of the service itself: logged, and not detailed to the client.
    fn internal(error: &impl std::fmt::Display) -> Self {
        tracing::error!("{error}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error (see the service's log)")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(ErrorBody { error: self.message })).into_response()
    }
}

impl From<EditError> for ApiError {
    fn from(error: EditError) -> Self {
        let status = match &error {
            EditError::Invalid(_) | EditError::BadInput(_) => StatusCode::BAD_REQUEST,
            EditError::NoSuchPlayer | EditError::NoSuchDevice => StatusCode::NOT_FOUND,
            EditError::CartridgeTaken { .. } | EditError::DeviceNameTaken(_) => StatusCode::CONFLICT,
            EditError::Db(error) => return Self::internal(error),
        };
        Self::new(status, error.to_string())
    }
}

impl From<AppError> for ApiError {
    fn from(error: AppError) -> Self {
        Self::internal(&error)
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::internal(&error)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        Self::new(rejection.status(), rejection.body_text())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::new(rejection.status(), rejection.body_text())
    }
}

impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        Self::new(rejection.status(), rejection.body_text())
    }
}

type ApiResult<T> = Result<T, ApiError>;

/// A JSON request body, or why it is refused.
type Body<T> = Result<Json<T>, JsonRejection>;

/// The answer to a configuration edit; tells the listeners if the edit was made.
fn edited(app: &App, result: Result<(), EditError>) -> ApiResult<StatusCode> {
    result?;
    app.changed(Change::Configuration);
    Ok(StatusCode::NO_CONTENT)
}

// --- Login ---

/// A request with a parent's session token.
pub struct ParentSession {
    token: String,
}

impl FromRequestParts<Arc<App>> for ParentSession {
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        app: &Arc<App>,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        std::future::ready(Self::from_parts(parts, app))
    }
}

impl ParentSession {
    fn from_parts(parts: &Parts, app: &App) -> ApiResult<Self> {
        let unauthorized = || ApiError::new(StatusCode::UNAUTHORIZED, "log in first (the session is over or unknown)");
        let token = auth::bearer_token(&parts.headers).ok_or_else(unauthorized)?;
        match app.store().web_session(token, app.now())? {
            Some(_) => Ok(Self { token: token.to_owned() }),
            None => Err(unauthorized()),
        }
    }
}

async fn login(State(app): State<Arc<App>>, body: Body<Credentials>) -> ApiResult<Json<Session>> {
    let Json(credentials) = body?;
    match app.log_in(credentials.password).await? {
        Login::Opened(session) => Ok(Json(session)),
        Login::Refused => Err(ApiError::new(StatusCode::UNAUTHORIZED, "wrong password")),
    }
}

async fn logout(State(app): State<Arc<App>>, parent: ParentSession) -> ApiResult<StatusCode> {
    app.store().delete_web_session(&parent.token)?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Dashboard ---

async fn dashboard(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<Json<Dashboard>> {
    let overview = app.overview()?;
    let settings = app.store().settings()?;
    let wait = app.wait_state()?;
    let unknown_cartridges = overview
        .unknown_cartridges()
        .iter()
        .map(|unknown| SeenCartridge {
            uid: unknown.sighting.uid.clone(),
            device_id: unknown.device.id.clone(),
            console: unknown.device.name.clone(),
            seen_at: unknown.seen_at(),
        })
        .collect();
    Ok(Json(Dashboard {
        now: overview.now,
        day_start: settings.day_start,
        timezone: settings.timezone,
        consoles: overview.devices.iter().map(DeviceRow::console).collect(),
        unknown_cartridges,
        wait,
        problems: overview.problems.iter().map(ToString::to_string).collect(),
        players: overview.players,
    }))
}

// --- Players and cartridges ---

async fn create_player(
    State(app): State<Arc<App>>,
    _: ParentSession,
    body: Body<NewPlayer>,
) -> ApiResult<(StatusCode, Json<CreatedPlayer>)> {
    let Json(new) = body?;
    let id = app.create_player(&new.fields, &new.cartridge)?;
    Ok((StatusCode::CREATED, Json(CreatedPlayer { id })))
}

async fn update_player(
    State(app): State<Arc<App>>,
    _: ParentSession,
    Path(id): Path<String>,
    body: Body<PlayerFields>,
) -> ApiResult<StatusCode> {
    let Json(fields) = body?;
    let result = app.store().update_player(&PlayerId(id), &fields);
    edited(&app, result)
}

async fn remove_player(State(app): State<Arc<App>>, _: ParentSession, Path(id): Path<String>) -> ApiResult<StatusCode> {
    app.remove_player(&PlayerId(id))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reset_player(State(app): State<Arc<App>>, _: ParentSession, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let result = app.store().reset_day(&PlayerId(id), app.now());
    edited(&app, result)
}

async fn start_wait(State(app): State<Arc<App>>, _: ParentSession, Path(id): Path<String>) -> ApiResult<Json<WaitState>> {
    let now = app.now();
    let wait = app.store().start_wait(&PlayerId(id), now)?;
    Ok(Json(wait.state(now)))
}

async fn wait(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<Json<Option<WaitState>>> {
    Ok(Json(app.wait_state()?))
}

async fn stop_wait(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<StatusCode> {
    app.store().stop_wait()?;
    Ok(StatusCode::NO_CONTENT)
}

async fn assign_cartridge(State(app): State<Arc<App>>, _: ParentSession, body: Body<Assignment>) -> ApiResult<StatusCode> {
    let Json(assignment) = body?;
    let result = app.store().assign_cartridge(&assignment.uid, &assignment.player_id);
    edited(&app, result)
}

async fn unassign_cartridge(State(app): State<Arc<App>>, _: ParentSession, Path(uid): Path<String>) -> ApiResult<StatusCode> {
    let result = app.store().unassign_cartridge(&CartridgeUid(uid));
    edited(&app, result)
}

// --- Games ---

async fn games(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<Json<GameList>> {
    Ok(Json(GameList { games: app.store().games()? }))
}

async fn edit_games(State(app): State<Arc<App>>, _: ParentSession, body: Body<GameEdits>) -> ApiResult<StatusCode> {
    let Json(edits) = body?;
    let result = app.store().edit_games(&edits.games);
    edited(&app, result)
}

// --- Consoles ---

async fn consoles(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<Json<ConsoleList>> {
    let store = app.store();
    let consoles = store.devices()?.iter().map(DeviceRow::console).collect();
    let epochs = store
        .epochs()?
        .into_iter()
        .map(|epoch| Epoch {
            device_id: epoch.device_id,
            epoch: epoch.epoch,
            acked_seq: epoch.acked_seq,
            highest_seq: epoch.highest_seq,
        })
        .collect();
    Ok(Json(ConsoleList { consoles, epochs }))
}

fn console_token(app: &App, new: NewToken) -> ConsoleToken {
    ConsoleToken { device_id: new.device_id, token: new.token, service_url: app.options.public_url.clone() }
}

async fn create_console(
    State(app): State<Arc<App>>,
    _: ParentSession,
    body: Body<NewConsole>,
) -> ApiResult<(StatusCode, Json<ConsoleToken>)> {
    let Json(console) = body?;
    let new = app.store().create_device(&console.name, app.now())?;
    app.changed(Change::Configuration);
    Ok((StatusCode::CREATED, Json(console_token(&app, new))))
}

async fn renew_token(State(app): State<Arc<App>>, _: ParentSession, Path(id): Path<String>) -> ApiResult<Json<ConsoleToken>> {
    let new = app.store().renew_token(&DeviceId(id), app.now())?;
    Ok(Json(console_token(&app, new)))
}

async fn revoke_console(State(app): State<Arc<App>>, _: ParentSession, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let result = app.store().revoke_tokens(&DeviceId(id), app.now());
    edited(&app, result)
}

// --- History and reports ---

#[derive(Debug, Deserialize)]
struct HistoryQuery {
    /// How many days back, from 1 to [`MAX_HISTORY_DAYS`]; [`HISTORY_DAYS`] when absent.
    days: Option<u32>,
    /// Only this player's play.
    player: Option<PlayerId>,
}

async fn history(
    State(app): State<Arc<App>>,
    _: ParentSession,
    query: Result<Query<HistoryQuery>, QueryRejection>,
) -> ApiResult<Json<History>> {
    let Query(query) = query?;
    let days = query.days.unwrap_or(HISTORY_DAYS);
    if !(1..=MAX_HISTORY_DAYS).contains(&days) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, format!("days must be from 1 to {MAX_HISTORY_DAYS}")));
    }
    let until = app.now();
    let from = until - f64::from(days) * 86400.0;
    Ok(Json(History { days: app.history(from, until, query.player.as_ref())? }))
}

fn summary(report: &StoredReport) -> ReportSummary {
    ReportSummary {
        id: report.id,
        window_start: report.window_start,
        window_end: report.window_end,
        generated_at: report.generated_at,
        amended_at: report.amended_at,
        delivered_at: report.delivered_at,
    }
}

async fn reports(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<Json<ReportList>> {
    let reports = app.store().reports_ending_after(f64::NEG_INFINITY)?.iter().map(summary).collect();
    Ok(Json(ReportList { reports }))
}

async fn report(
    State(app): State<Arc<App>>,
    _: ParentSession,
    id: Result<Path<i64>, PathRejection>,
) -> ApiResult<Json<FullReport>> {
    let Path(id) = id?;
    let Some(stored) = app.store().report(id)? else {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "no such report"));
    };
    let body = serde_json::from_str(&stored.body).map_err(|error| ApiError::internal(&error))?;
    Ok(Json(FullReport { summary: summary(&stored), body }))
}

// --- Settings ---

async fn settings(State(app): State<Arc<App>>, _: ParentSession) -> ApiResult<Json<Settings>> {
    Ok(Json(Settings {
        play: app.store().settings()?,
        report_at: app.options.report_schedule.to_string(),
        is_mqtt_enabled: app.delivery.is_some(),
    }))
}

async fn update_settings(State(app): State<Arc<App>>, _: ParentSession, body: Body<PlaySettings>) -> ApiResult<StatusCode> {
    let Json(settings) = body?;
    let result = app.store().set_settings(&settings);
    edited(&app, result)
}
