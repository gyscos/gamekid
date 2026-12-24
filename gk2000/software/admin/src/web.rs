//! The parents' admin page: server-rendered HTML forms behind a password login, with a CSRF token
//! in every form.

use std::collections::HashMap;
use std::sync::Arc;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use gamekid_admin_api::{FirstCartridge, HISTORY_DAYS, MAX_HISTORY_DAYS, normalize_uid};
use gamekid_core::{CapKind, Caps, DayStart, MAX_CAP_MIN, PlayDays, PlayerId};
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::app::{App, AppError, Change, Login, Overview, UnknownSighting};
use crate::auth;
use crate::format;
use crate::report::{self, Body};
use crate::store::{DeviceId, DeviceRow, EditError, PlayerFields, PlaySettings, WaitState};

/// Days of play shown on a player's page.
const PLAYER_HISTORY_DAYS: u32 = 7;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/", get(dashboard))
        .route("/login", get(login_page).post(login))
        .route("/logout", post(logout))
        .route("/players/new", get(new_player_page))
        .route("/players", post(create_player))
        .route("/players/{id}", get(player_page).post(update_player))
        .route("/players/{id}/reset", post(reset_player))
        .route("/players/{id}/remove", post(remove_player))
        .route("/players/{id}/wait", get(wait_page).post(start_wait))
        .route("/wait/stop", post(stop_wait))
        .route("/cartridges/assign", post(assign_cartridge))
        .route("/cartridges/unassign", post(unassign_cartridge))
        .route("/consoles", get(consoles_page).post(create_console))
        .route("/consoles/{id}/token", post(renew_token))
        .route("/consoles/{id}/revoke", post(revoke_console))
        .route("/history", get(history_page))
        .route("/reports", get(reports_page))
        .route("/reports/{id}", get(report_page))
        .route("/settings", get(settings_page).post(update_settings))
        .route("/healthz", get(|| async { "ok" }))
}

/// Security headers on every page.
pub async fn security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    headers.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'"),
    );
    response
}

// --- Errors and flash messages ---

pub struct WebError(String);

impl<E: std::fmt::Display> From<E> for WebError {
    fn from(error: E) -> Self {
        Self(error.to_string())
    }
}

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        tracing::error!("{}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, "Internal error (see the service's log)").into_response()
    }
}

type PageResult = Result<Response, WebError>;

fn render(page: &impl Template) -> PageResult {
    Ok(Html(page.render()?).into_response())
}

/// Messages carried by a redirect after a form.
#[derive(Debug, Default, Deserialize)]
pub struct Flash {
    error: Option<String>,
    notice: Option<String>,
}

fn redirect_with(path: &str, key: &str, text: &str) -> Response {
    let query = serde_urlencoded::to_string([(key, text)]).expect("strings encode");
    Redirect::to(&format!("{path}?{query}")).into_response()
}

/// Back to `path`, with the outcome of an edit.
fn after_edit(path: &str, result: Result<(), EditError>, app: &App, notice: &str) -> PageResult {
    match result {
        Ok(()) => {
            app.changed(Change::Configuration);
            Ok(redirect_with(path, "notice", notice))
        }
        Err(EditError::Db(error)) => Err(error.into()),
        Err(error) => Ok(redirect_with(path, "error", &error.to_string())),
    }
}

// --- Login ---

/// A request from a logged-in parent.
pub struct Parent {
    csrf: String,
}

impl FromRequestParts<Arc<App>> for Parent {
    type Rejection = Response;

    fn from_request_parts(
        parts: &mut Parts,
        app: &Arc<App>,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        std::future::ready(Self::from_headers(parts, app))
    }
}

impl Parent {
    fn from_headers(parts: &Parts, app: &App) -> Result<Self, Response> {
        let cookie = parts
            .headers
            .get(header::COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| auth::cookie_value(value, auth::COOKIE));
        let session = cookie.map(|cookie| app.store().web_session(cookie, app.now()));
        match session {
            Some(Ok(Some(session))) => Ok(Self { csrf: session.csrf }),
            Some(Err(error)) => Err(WebError::from(error).into_response()),
            _ => Err(Redirect::to("/login").into_response()),
        }
    }
}

/// A form posted by a logged-in parent, with a valid CSRF token.
pub struct CsrfForm<T>(pub T);

#[derive(Deserialize)]
struct CsrfField {
    csrf: String,
}

impl<T: DeserializeOwned> FromRequest<Arc<App>> for CsrfForm<T> {
    type Rejection = Response;

    async fn from_request(request: Request, app: &Arc<App>) -> Result<Self, Self::Rejection> {
        let (parts, body) = request.into_parts();
        let parent = Parent::from_headers(&parts, app)?;
        let bytes = Bytes::from_request(Request::from_parts(parts, body), app).await.map_err(IntoResponse::into_response)?;
        let field: CsrfField =
            serde_urlencoded::from_bytes(&bytes).map_err(|_| (StatusCode::FORBIDDEN, "Missing form token").into_response())?;
        let is_valid = field.csrf.len() == parent.csrf.len()
            && field.csrf.bytes().zip(parent.csrf.bytes()).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0;
        if !is_valid {
            return Err((StatusCode::FORBIDDEN, "Stale form: reload the page").into_response());
        }
        let form = serde_urlencoded::from_bytes(&bytes)
            .map_err(|error| (StatusCode::BAD_REQUEST, format!("Bad form: {error}")).into_response())?;
        Ok(Self(form))
    }
}

/// What the shared layout shows.
pub struct Layout {
    pub csrf: String,
    pub error: Option<String>,
    pub notice: Option<String>,
}

impl Layout {
    fn new(parent: Parent, flash: Flash) -> Self {
        Self { csrf: parent.csrf, error: flash.error, notice: flash.notice }
    }
}

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage {
    error: Option<String>,
}

async fn login_page() -> PageResult {
    render(&LoginPage { error: None })
}

#[derive(Deserialize)]
struct LoginForm {
    password: String,
}

async fn login(State(app): State<Arc<App>>, Form(form): Form<LoginForm>) -> PageResult {
    let Login::Opened(session) = app.log_in(form.password).await? else {
        return render(&LoginPage { error: Some("Wrong password.".to_owned()) });
    };
    let mut response = Redirect::to("/").into_response();
    let cookie = auth::set_cookie(&session.token, app.options.is_https());
    response.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie)?);
    Ok(response)
}

#[derive(Deserialize)]
struct Empty {}

async fn logout(State(app): State<Arc<App>>, headers: axum::http::HeaderMap, CsrfForm(Empty {}): CsrfForm<Empty>) -> PageResult {
    if let Some(cookie) = headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| auth::cookie_value(value, auth::COOKIE))
    {
        app.store().delete_web_session(cookie)?;
    }
    let mut response = Redirect::to("/login").into_response();
    response.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&auth::set_cookie("", app.options.is_https()))?);
    Ok(response)
}

// --- Dashboard ---

pub struct Choice {
    pub id: String,
    pub name: String,
}

pub struct UnknownView {
    pub uid: String,
    pub console: String,
    pub ago: String,
}

pub struct PlayerSummary {
    pub id: String,
    pub name: String,
    pub colour: String,
    pub today: String,
    pub standing: String,
    pub caps: String,
    pub cartridges: Vec<String>,
    pub playing_on: Option<String>,
}

pub struct ConsoleSummary {
    pub id: String,
    pub name: String,
    pub last_seen: String,
    pub warnings: Vec<String>,
    pub has_token: bool,
}

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardPage {
    layout: Layout,
    problems: Vec<String>,
    unknown: Vec<UnknownView>,
    players: Vec<PlayerSummary>,
    consoles: Vec<ConsoleSummary>,
    choices: Vec<Choice>,
    waiting: Option<WaitingView>,
}

/// A player who waits for the next unknown cartridge.
pub struct WaitingView {
    pub id: String,
    pub name: String,
    pub until: String,
}

/// The wait that is still on, for display.
fn waiting_view(app: &App, overview: &Overview) -> Result<Option<WaitingView>, AppError> {
    let Some(WaitState::Waiting { player_id, until, .. }) = app.wait_state()? else {
        return Ok(None);
    };
    let Some(view) = overview.players.iter().find(|view| view.player.id == player_id) else {
        return Ok(None);
    };
    Ok(Some(WaitingView {
        id: player_id.0,
        name: view.player.name.clone(),
        until: format::clock(until, overview.days.timezone()),
    }))
}

fn choices(overview: &Overview) -> Vec<Choice> {
    overview.players.iter().map(|view| Choice { id: view.player.id.0.clone(), name: view.player.name.clone() }).collect()
}

fn unknown_views(overview: &Overview) -> Vec<UnknownView> {
    overview.unknown_cartridges().iter().map(|unknown| unknown_view(unknown, overview.now)).collect()
}

fn unknown_view(unknown: &UnknownSighting<'_>, now: f64) -> UnknownView {
    UnknownView {
        uid: unknown.sighting.uid.0.clone(),
        console: unknown.device.name.clone(),
        ago: format::ago(now - unknown.seen_at()),
    }
}

fn console_summary(device: &DeviceRow, overview: &Overview) -> ConsoleSummary {
    let tz = overview.days.timezone();
    let warnings = format::console_warnings(&device.console());
    ConsoleSummary {
        id: device.id.0.clone(),
        name: device.name.clone(),
        last_seen: device.last_seen.map_or_else(
            || "never".to_owned(),
            |at| format!("{} ({})", format::ago(overview.now - at), format::moment(at, overview.now, tz)),
        ),
        warnings,
        has_token: device.has_token,
    }
}

async fn dashboard(State(app): State<Arc<App>>, parent: Parent, Query(flash): Query<Flash>) -> PageResult {
    let overview = app.overview()?;
    let players = overview
        .players
        .iter()
        .map(|view| PlayerSummary {
            id: view.player.id.0.clone(),
            name: view.player.name.clone(),
            colour: format::colour_hex(view.player.colour),
            today: format::duration(view.standing.today_s),
            standing: format::standing(&view.standing, overview.now, overview.days.timezone()),
            caps: format::caps(view.player.caps),
            cartridges: view.player.cartridges.iter().map(|uid| uid.0.clone()).collect(),
            playing_on: view.playing_on.clone(),
        })
        .collect();
    render(&DashboardPage {
        layout: Layout::new(parent, flash),
        problems: overview.problems.iter().map(|problem| format!("Consoles refuse this configuration: {problem}.")).collect(),
        unknown: unknown_views(&overview),
        players,
        consoles: overview.devices.iter().map(|device| console_summary(device, &overview)).collect(),
        choices: choices(&overview),
        waiting: waiting_view(&app, &overview)?,
    })
}

// --- Players ---

#[derive(Template)]
#[template(path = "player.html")]
struct PlayerPage {
    layout: Layout,
    /// `None` for a new player.
    id: Option<String>,
    name: String,
    colour: String,
    is_unlimited: bool,
    session_min: String,
    daily_min: String,
    wait_min: String,
    standing: String,
    today: String,
    cartridges: Vec<String>,
    unknown: Vec<UnknownView>,
    history: Vec<HistoryDay>,
    /// Removing this player leaves the consoles open to everyone.
    is_last_player: bool,
    /// New player: the cartridge choice that is ticked (a `PlayerForm::cartridge` value), and the
    /// typed UID.
    checked_cartridge: String,
    typed_uid: String,
    /// Existing player: whether they wait for the next unknown cartridge.
    is_waiting: bool,
}

#[derive(Deserialize)]
struct NewPlayerQuery {
    #[serde(flatten)]
    flash: Flash,
    /// An unknown cartridge to give the new player.
    #[serde(default)]
    cartridge: Option<String>,
}

const NEW_PLAYER_COLOUR: [u8; 3] = [150, 92, 200];
const NEW_PLAYER_CAPS: Caps = Caps { session_min: 30, daily_min: 60, wait_min: 30 };

async fn new_player_page(State(app): State<Arc<App>>, parent: Parent, Query(query): Query<NewPlayerQuery>) -> PageResult {
    let overview = app.overview()?;
    let unknown = unknown_views(&overview);
    let preset = query.cartridge.map(|uid| normalize_uid(&uid).0);
    let (checked_cartridge, typed_uid) = match preset {
        None => ("next".to_owned(), String::new()),
        Some(uid) if unknown.iter().any(|card| card.uid == uid) => (format!("seen:{uid}"), String::new()),
        Some(uid) => ("typed".to_owned(), uid),
    };
    render(&PlayerPage {
        layout: Layout::new(parent, query.flash),
        id: None,
        name: String::new(),
        colour: format::colour_hex(NEW_PLAYER_COLOUR),
        is_unlimited: false,
        session_min: NEW_PLAYER_CAPS.session_min.to_string(),
        daily_min: NEW_PLAYER_CAPS.daily_min.to_string(),
        wait_min: NEW_PLAYER_CAPS.wait_min.to_string(),
        standing: String::new(),
        today: String::new(),
        cartridges: Vec::new(),
        unknown,
        history: Vec::new(),
        is_last_player: false,
        checked_cartridge,
        typed_uid,
        is_waiting: false,
    })
}

async fn player_page(
    State(app): State<Arc<App>>,
    parent: Parent,
    Path(id): Path<String>,
    Query(flash): Query<Flash>,
) -> PageResult {
    let overview = app.overview()?;
    let Some(view) = overview.players.iter().find(|view| view.player.id.0 == id) else {
        return Ok(redirect_with("/", "error", "No such player."));
    };
    let caps = view.player.caps.unwrap_or(NEW_PLAYER_CAPS);
    let until = overview.now;
    let from = until - f64::from(PLAYER_HISTORY_DAYS) * 86400.0;
    let history = history_days(&app, &overview, from, until, Some(&view.player.id))?;
    let is_waiting = matches!(app.wait_state()?, Some(WaitState::Waiting { player_id, .. }) if player_id == view.player.id);
    render(&PlayerPage {
        layout: Layout::new(parent, flash),
        id: Some(id.clone()),
        name: view.player.name.clone(),
        colour: format::colour_hex(view.player.colour),
        is_unlimited: view.player.caps.is_none(),
        session_min: caps.session_min.to_string(),
        daily_min: caps.daily_min.to_string(),
        wait_min: caps.wait_min.to_string(),
        standing: format::standing(&view.standing, overview.now, overview.days.timezone()),
        today: format::duration(view.standing.today_s),
        cartridges: view.player.cartridges.iter().map(|uid| uid.0.clone()).collect(),
        unknown: unknown_views(&overview),
        history,
        is_last_player: overview.players.len() == 1,
        checked_cartridge: String::new(),
        typed_uid: String::new(),
        is_waiting,
    })
}

#[derive(Deserialize)]
struct PlayerForm {
    name: String,
    colour: String,
    /// Checkbox: present when ticked.
    unlimited: Option<String>,
    #[serde(default)]
    session_min: String,
    #[serde(default)]
    daily_min: String,
    #[serde(default)]
    wait_min: String,
    /// A new player's first cartridge: `later`, `next` (the next unknown cartridge that a console
    /// reads), `typed` (`typed_uid`) or `seen:UID` (an unknown cartridge that a console read).
    #[serde(default)]
    cartridge: String,
    #[serde(default)]
    typed_uid: String,
}

fn parse_minutes(cap: CapKind, text: &str) -> Result<u32, String> {
    let label = cap.field().trim_end_matches("_min");
    match text.trim().parse::<u32>() {
        Ok(minutes) if (1..=MAX_CAP_MIN).contains(&minutes) => Ok(minutes),
        _ => Err(format!("The {label} cap must be a whole number of minutes from 1 to {MAX_CAP_MIN}.")),
    }
}

impl PlayerForm {
    fn first_cartridge(&self) -> Result<FirstCartridge, String> {
        match self.cartridge.as_str() {
            "" | "later" => Ok(FirstCartridge::Later),
            "next" => Ok(FirstCartridge::Next),
            "typed" if self.typed_uid.trim().is_empty() => Err("Type the cartridge's UID.".to_owned()),
            "typed" => Ok(FirstCartridge::Uid(normalize_uid(&self.typed_uid))),
            choice => match choice.strip_prefix("seen:") {
                Some(uid) => Ok(FirstCartridge::Uid(normalize_uid(uid))),
                None => Err(format!("Unknown cartridge choice {choice:?}.")),
            },
        }
    }

    fn fields(&self) -> Result<PlayerFields, String> {
        let name = self.name.trim();
        let colour = format::parse_colour(&self.colour).ok_or("The colour is not #rrggbb.")?;
        let caps = match self.unlimited {
            Some(_) => None,
            None => Some(Caps {
                session_min: parse_minutes(CapKind::Session, &self.session_min)?,
                daily_min: parse_minutes(CapKind::Daily, &self.daily_min)?,
                wait_min: parse_minutes(CapKind::Wait, &self.wait_min)?,
            }),
        };
        Ok(PlayerFields { name: name.to_owned(), colour, caps })
    }
}

async fn create_player(State(app): State<Arc<App>>, CsrfForm(form): CsrfForm<PlayerForm>) -> PageResult {
    let (fields, first_cartridge) = match form.fields().and_then(|fields| Ok((fields, form.first_cartridge()?))) {
        Ok(parsed) => parsed,
        Err(error) => return Ok(redirect_with("/players/new", "error", &error)),
    };
    let id = match app.create_player(&fields, &first_cartridge) {
        Ok(id) => id,
        Err(EditError::Db(error)) => return Err(error.into()),
        Err(error) => return Ok(redirect_with("/players/new", "error", &error.to_string())),
    };
    let path = format!("/players/{id}");
    match first_cartridge {
        FirstCartridge::Later => Ok(redirect_with(&path, "notice", "Player added.")),
        FirstCartridge::Next => Ok(Redirect::to(&format!("{path}/wait")).into_response()),
        FirstCartridge::Uid(_) => Ok(redirect_with(&path, "notice", "Player added with their cartridge.")),
    }
}

// --- Waiting for a cartridge ---

/// Seconds between reloads of the waiting page.
const WAIT_REFRESH_S: u32 = 3;

#[derive(Template)]
#[template(path = "wait.html")]
struct WaitPage {
    layout: Layout,
    id: String,
    name: String,
    until: String,
    refresh_s: u32,
}

async fn start_wait(State(app): State<Arc<App>>, Path(id): Path<String>, CsrfForm(Empty {}): CsrfForm<Empty>) -> PageResult {
    let path = format!("/players/{id}");
    match app.store().start_wait(&PlayerId(id), app.now()) {
        Ok(_) => Ok(Redirect::to(&format!("{path}/wait")).into_response()),
        Err(EditError::Db(error)) => Err(error.into()),
        Err(error) => Ok(redirect_with(&path, "error", &error.to_string())),
    }
}

/// Waits (reloading itself) until a console reads a new cartridge for the player, then goes back to
/// their page.
async fn wait_page(
    State(app): State<Arc<App>>,
    parent: Parent,
    Path(id): Path<String>,
    Query(flash): Query<Flash>,
) -> PageResult {
    let path = format!("/players/{id}");
    let overview = app.overview()?;
    let Some(view) = overview.players.iter().find(|view| view.player.id.0 == id) else {
        return Ok(redirect_with("/", "error", "No such player."));
    };
    let until = match app.wait_state()?.filter(|wait| wait.player_id() == &view.player.id) {
        None => return Ok(redirect_with(&path, "error", "Not waiting for a cartridge.")),
        Some(WaitState::Done { uid, .. }) => {
            return Ok(redirect_with(&path, "notice", &format!("Cartridge {uid} is now {}'s.", view.player.name)));
        }
        Some(WaitState::Expired { .. }) => {
            app.store().stop_wait()?;
            return Ok(redirect_with(&path, "error", "No new cartridge was read: stopped waiting."));
        }
        Some(WaitState::Waiting { until, .. }) => until,
    };
    render(&WaitPage {
        layout: Layout::new(parent, flash),
        id,
        name: view.player.name.clone(),
        until: format::clock(until, overview.days.timezone()),
        refresh_s: WAIT_REFRESH_S,
    })
}

#[derive(Deserialize)]
struct StopWaitForm {
    #[serde(default)]
    back: String,
}

async fn stop_wait(State(app): State<Arc<App>>, CsrfForm(form): CsrfForm<StopWaitForm>) -> PageResult {
    app.store().stop_wait()?;
    Ok(redirect_with(local_path(&form.back), "notice", "Stopped waiting for a cartridge."))
}

async fn update_player(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    CsrfForm(form): CsrfForm<PlayerForm>,
) -> PageResult {
    let path = format!("/players/{id}");
    let fields = match form.fields() {
        Ok(fields) => fields,
        Err(error) => return Ok(redirect_with(&path, "error", &error)),
    };
    let result = app.store().update_player(&PlayerId(id), &fields);
    after_edit(&path, result, &app, "Saved.")
}

async fn reset_player(State(app): State<Arc<App>>, Path(id): Path<String>, CsrfForm(Empty {}): CsrfForm<Empty>) -> PageResult {
    let result = app.store().reset_day(&PlayerId(id.clone()), app.now());
    after_edit(&format!("/players/{id}"), result, &app, "Day reset: earlier play is forgiven.")
}

async fn remove_player(State(app): State<Arc<App>>, Path(id): Path<String>, CsrfForm(Empty {}): CsrfForm<Empty>) -> PageResult {
    match app.remove_player(&PlayerId(id.clone())) {
        Ok(()) => Ok(redirect_with("/", "notice", "Player removed.")),
        Err(EditError::Db(error)) => Err(error.into()),
        Err(error) => Ok(redirect_with(&format!("/players/{id}"), "error", &error.to_string())),
    }
}

#[derive(Deserialize)]
struct AssignForm {
    uid: String,
    player_id: String,
    /// Where to go back to.
    #[serde(default)]
    back: String,
}

/// Only local paths, so a form can't send the parent elsewhere.
fn local_path(back: &str) -> &str {
    if back.starts_with('/') && !back.starts_with("//") { back } else { "/" }
}

async fn assign_cartridge(State(app): State<Arc<App>>, CsrfForm(form): CsrfForm<AssignForm>) -> PageResult {
    let result = app.store().assign_cartridge(&normalize_uid(&form.uid), &PlayerId(form.player_id.clone()));
    after_edit(local_path(&form.back), result, &app, "Cartridge assigned.")
}

#[derive(Deserialize)]
struct UnassignForm {
    uid: String,
    #[serde(default)]
    back: String,
}

async fn unassign_cartridge(State(app): State<Arc<App>>, CsrfForm(form): CsrfForm<UnassignForm>) -> PageResult {
    let result = app.store().unassign_cartridge(&normalize_uid(&form.uid));
    after_edit(local_path(&form.back), result, &app, "Cartridge removed.")
}

// --- Consoles ---

pub struct EpochView {
    pub console: String,
    pub epoch: String,
    pub acked_seq: u64,
    pub highest_seq: u64,
}

#[derive(Template)]
#[template(path = "consoles.html")]
struct ConsolesPage {
    layout: Layout,
    consoles: Vec<ConsoleSummary>,
    epochs: Vec<EpochView>,
}

#[derive(Template)]
#[template(path = "token.html")]
struct TokenPage {
    layout: Layout,
    console: String,
    token: String,
    service_url: String,
}

async fn consoles_page(State(app): State<Arc<App>>, parent: Parent, Query(flash): Query<Flash>) -> PageResult {
    let overview = app.overview()?;
    let names: HashMap<&DeviceId, &str> = overview.devices.iter().map(|device| (&device.id, device.name.as_str())).collect();
    let epochs = app
        .store()
        .epochs()?
        .into_iter()
        .map(|epoch| EpochView {
            console: names.get(&epoch.device_id).map_or_else(|| epoch.device_id.0.clone(), |name| (*name).to_owned()),
            epoch: epoch.epoch,
            acked_seq: epoch.acked_seq,
            highest_seq: epoch.highest_seq,
        })
        .collect();
    render(&ConsolesPage {
        layout: Layout::new(parent, flash),
        consoles: overview.devices.iter().map(|device| console_summary(device, &overview)).collect(),
        epochs,
    })
}

#[derive(Deserialize)]
struct ConsoleForm {
    name: String,
}

fn token_page(app: &App, parent: Parent, console: String, token: String) -> PageResult {
    render(&TokenPage {
        layout: Layout::new(parent, Flash::default()),
        console,
        token,
        service_url: app.options.public_url.clone(),
    })
}

async fn create_console(State(app): State<Arc<App>>, parent: Parent, CsrfForm(form): CsrfForm<ConsoleForm>) -> PageResult {
    let created = app.store().create_device(&form.name, app.now());
    match created {
        Ok(new) => {
            app.changed(Change::Configuration);
            token_page(&app, parent, form.name.trim().to_owned(), new.token)
        }
        Err(EditError::Db(error)) => Err(error.into()),
        Err(error) => Ok(redirect_with("/consoles", "error", &error.to_string())),
    }
}

fn device_name(app: &App, id: &DeviceId) -> Result<Option<String>, AppError> {
    Ok(app.store().devices()?.into_iter().find(|device| &device.id == id).map(|device| device.name))
}

async fn renew_token(
    State(app): State<Arc<App>>,
    parent: Parent,
    Path(id): Path<String>,
    CsrfForm(Empty {}): CsrfForm<Empty>,
) -> PageResult {
    let id = DeviceId(id);
    let Some(name) = device_name(&app, &id)? else { return Ok(redirect_with("/consoles", "error", "No such console.")) };
    let renewed = app.store().renew_token(&id, app.now());
    match renewed {
        Ok(new) => token_page(&app, parent, name, new.token),
        Err(EditError::Db(error)) => Err(error.into()),
        Err(error) => Ok(redirect_with("/consoles", "error", &error.to_string())),
    }
}

async fn revoke_console(State(app): State<Arc<App>>, Path(id): Path<String>, CsrfForm(Empty {}): CsrfForm<Empty>) -> PageResult {
    let result = app.store().revoke_tokens(&DeviceId(id), app.now());
    after_edit("/consoles", result, &app, "Token revoked: that console can no longer connect.")
}

// --- History ---

pub struct HistoryRow {
    pub start: String,
    pub end: String,
    pub player: String,
    pub game: String,
    pub played: String,
    pub console: String,
    pub is_open: bool,
}

pub struct HistoryDay {
    pub label: String,
    pub total: String,
    pub rows: Vec<HistoryRow>,
}

#[derive(Template)]
#[template(path = "history.html")]
struct HistoryPage {
    layout: Layout,
    choices: Vec<Choice>,
    selected: String,
    days: u32,
    history: Vec<HistoryDay>,
}

#[derive(Deserialize)]
struct HistoryQuery {
    #[serde(default)]
    player: String,
    /// How many days back.
    #[serde(default)]
    days: String,
}

/// Play that started in `from..until`, by play day (latest first).
fn history_days(app: &App, overview: &Overview, from: f64, until: f64, player: Option<&PlayerId>) -> Result<Vec<HistoryDay>, AppError> {
    let tz = overview.days.timezone();
    let row = |play: gamekid_admin_api::HistoryPlay| HistoryRow {
        start: format::clock(play.play.start, tz),
        end: format::clock(play.play.end, tz),
        player: play.player,
        game: play.play.game.name,
        played: format::duration(play.play.played_s),
        console: play.console,
        is_open: play.play.is_open,
    };
    Ok(app
        .history(from, until, player)?
        .into_iter()
        .map(|day| HistoryDay {
            label: format::day(day.day),
            total: format::duration(day.played_s),
            rows: day.plays.into_iter().map(row).collect(),
        })
        .collect())
}

async fn history_page(
    State(app): State<Arc<App>>,
    parent: Parent,
    Query(query): Query<HistoryQuery>,
    Query(flash): Query<Flash>,
) -> PageResult {
    let overview = app.overview()?;
    let days = query.days.trim().parse().unwrap_or(HISTORY_DAYS).clamp(1, MAX_HISTORY_DAYS);
    let until = overview.now;
    let from = until - f64::from(days) * 86400.0;
    let player = (!query.player.is_empty()).then(|| PlayerId(query.player.clone()));
    let history = history_days(&app, &overview, from, until, player.as_ref())?;
    render(&HistoryPage { layout: Layout::new(parent, flash), choices: choices(&overview), selected: query.player, days, history })
}

// --- Reports ---

pub struct ReportLink {
    pub id: i64,
    pub label: String,
    pub amended: Option<String>,
    pub is_delivered: bool,
}

#[derive(Template)]
#[template(path = "reports.html")]
struct ReportsPage {
    layout: Layout,
    reports: Vec<ReportLink>,
}

fn timezone(app: &App) -> Result<TimeZone, AppError> {
    let settings = app.store().settings()?;
    Ok(PlayDays::new(settings.day_start, &settings.timezone)?.timezone().clone())
}

async fn reports_page(State(app): State<Arc<App>>, parent: Parent, Query(flash): Query<Flash>) -> PageResult {
    let tz = timezone(&app)?;
    let now = app.now();
    let reports = app
        .store()
        .reports_ending_after(f64::NEG_INFINITY)?
        .into_iter()
        .map(|report| ReportLink {
            id: report.id,
            label: format::week(report.window_start, report.window_end, &tz),
            amended: report.amended_at.map(|at| format::moment(at, now, &tz)),
            is_delivered: report.delivered_at.is_some(),
        })
        .collect();
    render(&ReportsPage { layout: Layout::new(parent, flash), reports })
}

pub struct SessionLine {
    pub start: String,
    pub end: String,
    pub played: String,
    pub games: String,
}

pub struct DayView {
    pub label: String,
    pub played: String,
    pub sessions: Vec<SessionLine>,
}

pub struct GameLine {
    pub name: String,
    pub played: String,
}

pub struct PlayerReportView {
    pub name: String,
    pub total: String,
    pub games: Vec<GameLine>,
    pub days: Vec<DayView>,
}

#[derive(Template)]
#[template(path = "report.html")]
struct ReportPage {
    layout: Layout,
    title: String,
    generated: String,
    amended: Option<String>,
    notes: Vec<String>,
    players: Vec<PlayerReportView>,
}

fn report_view(body: &Body, window_end: f64, tz: &TimeZone) -> (Vec<String>, Vec<PlayerReportView>) {
    let notes = body.consoles.iter().filter_map(|console| format::coverage(console, window_end, tz)).collect();
    let players = body
        .players
        .iter()
        .map(|player| PlayerReportView {
            name: player.name.clone(),
            total: format::duration(player.total_s),
            games: player.games.iter().map(|game| GameLine { name: game.name.clone(), played: format::duration(game.played_s) }).collect(),
            days: player
                .days
                .iter()
                .map(|day| DayView {
                    label: format::day(day.day),
                    played: format::duration(day.played_s),
                    sessions: day
                        .sessions
                        .iter()
                        .map(|session| SessionLine {
                            start: format::clock(session.start, tz),
                            end: format::clock(session.end, tz),
                            played: format::duration(session.played_s),
                            games: session.games.join(", "),
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    (notes, players)
}

async fn report_page(
    State(app): State<Arc<App>>,
    parent: Parent,
    Path(id): Path<i64>,
    Query(flash): Query<Flash>,
) -> PageResult {
    let tz = timezone(&app)?;
    let now = app.now();
    let Some(stored) = app.store().report(id)? else { return Ok(redirect_with("/reports", "error", "No such report.")) };
    let body: report::Body = serde_json::from_str(&stored.body)?;
    let (notes, players) = report_view(&body, stored.window_end, &tz);
    render(&ReportPage {
        layout: Layout::new(parent, flash),
        title: format::week(stored.window_start, stored.window_end, &tz),
        generated: format::moment(stored.generated_at, now, &tz),
        amended: stored.amended_at.map(|at| format::moment(at, now, &tz)),
        notes,
        players,
    })
}

// --- Settings ---

#[derive(Template)]
#[template(path = "settings.html")]
struct SettingsPage {
    layout: Layout,
    day_start: String,
    idle_lock_min: u32,
    timezone: String,
    schedule: String,
    is_mqtt_enabled: bool,
}

async fn settings_page(State(app): State<Arc<App>>, parent: Parent, Query(flash): Query<Flash>) -> PageResult {
    let settings = app.store().settings()?;
    render(&SettingsPage {
        layout: Layout::new(parent, flash),
        day_start: settings.day_start.to_string(),
        idle_lock_min: settings.idle_lock_min,
        timezone: settings.timezone,
        schedule: app.options.report_schedule.to_string(),
        is_mqtt_enabled: app.delivery.is_some(),
    })
}

#[derive(Deserialize)]
struct SettingsForm {
    day_start: String,
    idle_lock_min: String,
    timezone: String,
}

async fn update_settings(State(app): State<Arc<App>>, CsrfForm(form): CsrfForm<SettingsForm>) -> PageResult {
    let Ok(day_start) = form.day_start.trim().parse::<DayStart>() else {
        return Ok(redirect_with("/settings", "error", "The day start must be HH:MM."));
    };
    let Ok(idle_lock_min) = form.idle_lock_min.trim().parse::<u32>() else {
        return Ok(redirect_with("/settings", "error", "The idle lock must be a whole number of minutes."));
    };
    let settings = PlaySettings { day_start, idle_lock_min, timezone: form.timezone.trim().to_owned() };
    let result = app.store().set_settings(&settings);
    after_edit("/settings", result, &app, "Saved.")
}
