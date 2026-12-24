//! The parents' JSON API: bearer login, every operation of the admin page, and its errors.

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{ApiLogin, DAY, HOUR, Harness, MINUTE, MONDAY_15H, anonymous_json, body_json, play, segment};
use gamekid_admin::report;
use gamekid_admin::store::ENROLMENT_WAIT_S;
use gamekid_admin_api::{
    Assignment, ConsoleList, ConsoleToken, CreatedPlayer, Dashboard, ErrorBody, FirstCartridge, FullReport, History,
    NewConsole, NewPlayer, PlaySettings, PlayerFields, ReportList, Settings, WaitState,
};
use gamekid_core::{Availability, Caps, CartridgeUid, PlayerId, SegmentsRequest, Status, UnknownCartridge};
use serde_json::json;

const KID_CAPS: Caps = Caps { session_min: 30, daily_min: 60, wait_min: 20 };

fn uid(text: &str) -> CartridgeUid {
    CartridgeUid(text.to_owned())
}

fn kid_fields() -> PlayerFields {
    PlayerFields { name: "Kid".to_owned(), colour: [154, 92, 200], caps: Some(KID_CAPS) }
}

/// Sends `request`; checks the status and returns the error message.
async fn refused(harness: &Harness, request: Request<Body>, status: StatusCode) -> String {
    let response = harness.send(request).await;
    assert_eq!(response.status(), status);
    body_json::<ErrorBody>(response).await.error
}

async fn dashboard(harness: &Harness, api: &ApiLogin) -> Dashboard {
    let response = harness.send(api.call(Method::GET, "/api/admin/dashboard")).await;
    assert_eq!(response.status(), 200);
    body_json(response).await
}

async fn create(harness: &Harness, api: &ApiLogin, new: &NewPlayer) -> PlayerId {
    let response = harness.send(api.send(Method::POST, "/api/admin/players", new)).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    body_json::<CreatedPlayer>(response).await.id
}

async fn wait_state(harness: &Harness, api: &ApiLogin) -> Option<WaitState> {
    body_json(harness.send(api.call(Method::GET, "/api/admin/wait")).await).await
}

/// The console with `token` reports that it read the unknown cartridge `uid` at `seen_at`.
async fn read_unknown(harness: &Harness, token: &str, uid: &str, seen_at: f64) {
    let request = SegmentsRequest {
        epoch: "e_1".to_owned(),
        segments: vec![],
        unknown_cartridge: Some(UnknownCartridge { uid: CartridgeUid(uid.to_owned()), seen_at }),
        status: None,
    };
    assert_eq!(harness.console_sends(token, &request).await, 200);
}

#[tokio::test]
async fn a_bearer_token_from_the_password() {
    let harness = Harness::new(MONDAY_15H);
    let wrong = anonymous_json(Method::POST, "/api/admin/login", &json!({"password": "wrong"}));
    assert_eq!(refused(&harness, wrong, StatusCode::UNAUTHORIZED).await, "wrong password");
    let anonymous = Request::get("/api/admin/dashboard").body(Body::empty()).unwrap();
    refused(&harness, anonymous, StatusCode::UNAUTHORIZED).await;
    // A console token is not a parent's.
    let console = harness.add_console("gk2000");
    let as_console = ApiLogin { token: console.token };
    refused(&harness, as_console.call(Method::GET, "/api/admin/dashboard"), StatusCode::UNAUTHORIZED).await;

    let api = harness.api_login().await;
    let response = harness.send(api.call(Method::GET, "/api/admin/dashboard")).await;
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    // The token is a login session: the page takes it as a cookie too.
    let page = Request::get("/").header(header::COOKIE, format!("gk_session={}", api.token)).body(Body::empty()).unwrap();
    assert_eq!(harness.send(page).await.status(), 200);

    assert_eq!(harness.send(api.call(Method::POST, "/api/admin/logout")).await.status(), StatusCode::NO_CONTENT);
    refused(&harness, api.call(Method::GET, "/api/admin/dashboard"), StatusCode::UNAUTHORIZED).await;
    // Sessions end after 30 days.
    let api = harness.api_login().await;
    harness.set_now(MONDAY_15H + 31.0 * DAY);
    refused(&harness, api.call(Method::GET, "/api/admin/dashboard"), StatusCode::UNAUTHORIZED).await;
}

#[tokio::test]
async fn players_and_cartridges() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    let console = harness.add_console("gk2000");
    let parent_fields = PlayerFields { name: "Parent".to_owned(), colour: [200, 160, 60], caps: None };
    let parent =
        create(&harness, &api, &NewPlayer { fields: parent_fields, cartridge: FirstCartridge::Uid(uid("c0c0")) }).await;
    let kid = create(&harness, &api, &NewPlayer { fields: kid_fields(), cartridge: FirstCartridge::Later }).await;

    // Refused edits say why, and change nothing.
    let taken = NewPlayer { fields: kid_fields(), cartridge: FirstCartridge::Uid(uid("c0c0")) };
    let message = refused(&harness, api.send(Method::POST, "/api/admin/players", &taken), StatusCode::CONFLICT).await;
    assert_eq!(message, "cartridge c0c0 already belongs to Parent");
    let unnormalized = NewPlayer { fields: kid_fields(), cartridge: FirstCartridge::Uid(uid("C0:C1")) };
    refused(&harness, api.send(Method::POST, "/api/admin/players", &unnormalized), StatusCode::BAD_REQUEST).await;
    let nameless = NewPlayer { fields: PlayerFields { name: " ".to_owned(), ..kid_fields() }, cartridge: FirstCartridge::Later };
    let message = refused(&harness, api.send(Method::POST, "/api/admin/players", &nameless), StatusCode::BAD_REQUEST).await;
    assert_eq!(message, "a player needs a name");
    assert_eq!(harness.app.store().players().unwrap().len(), 2, "no player was made by refused requests");
    let zero_cap = PlayerFields { caps: Some(Caps { session_min: 0, ..KID_CAPS }), ..kid_fields() };
    refused(&harness, api.send(Method::PUT, &format!("/api/admin/players/{kid}"), &zero_cap), StatusCode::BAD_REQUEST).await;
    refused(&harness, api.send(Method::PUT, "/api/admin/players/p_nobody", &kid_fields()), StatusCode::NOT_FOUND).await;
    let bad_json = api.send(Method::PUT, &format!("/api/admin/players/{kid}"), &json!({"name": "Kid"}));
    assert!(harness.send(bad_json).await.status().is_client_error());

    // The kid plays on gk2000, then a console reads a new cartridge.
    let request = SegmentsRequest {
        epoch: "e_1".to_owned(),
        segments: vec![segment(1, play(&kid, MONDAY_15H - 20.0 * MINUTE, 20.0))],
        unknown_cartridge: Some(UnknownCartridge { uid: uid("a1a1"), seen_at: MONDAY_15H + 30.0 - 12.0 }),
        status: Some(Status { playing: Some(kid.clone()), clock: Some(MONDAY_15H + 30.0), ..Status::default() }),
    };
    assert_eq!(harness.console_sends(&console.token, &request).await, 200);
    let board = dashboard(&harness, &api).await;
    assert_eq!(board.now, MONDAY_15H);
    assert_eq!(board.timezone, "America/New_York");
    let kid_state = board.player(&kid).unwrap();
    assert_eq!(kid_state.standing.today_s, 20.0 * MINUTE);
    assert_eq!(kid_state.standing.availability, Availability::Free);
    assert_eq!(kid_state.playing_on.as_deref(), Some("gk2000"));
    assert_eq!(board.player(&parent).unwrap().player.cartridges, vec![uid("c0c0")]);
    assert_eq!(board.consoles[0].skew_s, Some(30.0));
    assert_eq!(board.unknown_cartridges.len(), 1);
    assert_eq!(board.unknown_cartridges[0].uid, uid("a1a1"));
    assert_eq!(board.unknown_cartridges[0].seen_at, MONDAY_15H - 12.0, "on the service's clock");

    // Give it to the kid, take it away, then give it again.
    let assignment = Assignment { uid: uid("a1a1"), player_id: kid.clone() };
    assert_eq!(harness.send(api.send(Method::POST, "/api/admin/cartridges", &assignment)).await.status(), 204);
    let board = dashboard(&harness, &api).await;
    assert_eq!(board.unknown_cartridges, vec![]);
    assert_eq!(board.player(&kid).unwrap().player.cartridges, vec![uid("a1a1")]);
    let to_parent = Assignment { uid: uid("a1a1"), player_id: parent.clone() };
    refused(&harness, api.send(Method::POST, "/api/admin/cartridges", &to_parent), StatusCode::CONFLICT).await;
    assert_eq!(harness.send(api.call(Method::DELETE, "/api/admin/cartridges/a1a1")).await.status(), 204);
    assert_eq!(dashboard(&harness, &api).await.player(&kid).unwrap().player.cartridges, vec![]);

    // Unlimited, then capped again; reset the day; remove.
    let unlimited = PlayerFields { caps: None, ..kid_fields() };
    assert_eq!(harness.send(api.send(Method::PUT, &format!("/api/admin/players/{kid}"), &unlimited)).await.status(), 204);
    assert_eq!(dashboard(&harness, &api).await.player(&kid).unwrap().player.caps, None);
    assert_eq!(harness.send(api.send(Method::PUT, &format!("/api/admin/players/{kid}"), &kid_fields())).await.status(), 204);
    assert_eq!(harness.send(api.call(Method::POST, &format!("/api/admin/players/{kid}/reset"))).await.status(), 204);
    let reset = dashboard(&harness, &api).await;
    assert_eq!(reset.player(&kid).unwrap().player.reset_at, Some(MONDAY_15H));
    assert_eq!(reset.player(&kid).unwrap().standing.today_s, 0.0);
    assert_eq!(harness.send(api.call(Method::DELETE, &format!("/api/admin/players/{kid}"))).await.status(), 204);
    assert!(dashboard(&harness, &api).await.player(&kid).is_none());
    refused(&harness, api.call(Method::DELETE, &format!("/api/admin/players/{kid}")), StatusCode::NOT_FOUND).await;
}

#[tokio::test]
async fn waiting_for_the_next_cartridge() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    let console = harness.add_console("gk2000");
    assert_eq!(wait_state(&harness, &api).await, None);
    // A cartridge read before the wait is not "the next one".
    read_unknown(&harness, &console.token, "b0b0", MONDAY_15H - 30.0).await;
    let kid = create(&harness, &api, &NewPlayer { fields: kid_fields(), cartridge: FirstCartridge::Next }).await;
    let waiting = WaitState::Waiting { player_id: kid.clone(), since: MONDAY_15H, until: MONDAY_15H + ENROLMENT_WAIT_S };
    assert_eq!(wait_state(&harness, &api).await, Some(waiting.clone()));
    assert_eq!(dashboard(&harness, &api).await.wait, Some(waiting));

    harness.set_now(MONDAY_15H + 40.0);
    read_unknown(&harness, &console.token, "b1b1", MONDAY_15H + 35.0).await;
    assert_eq!(wait_state(&harness, &api).await, Some(WaitState::Done { player_id: kid.clone(), uid: uid("b1b1") }));
    assert_eq!(dashboard(&harness, &api).await.player(&kid).unwrap().player.cartridges, vec![uid("b1b1")]);

    // A second wait runs out.
    let started = harness.send(api.call(Method::POST, &format!("/api/admin/players/{kid}/wait"))).await;
    assert!(matches!(body_json(started).await, WaitState::Waiting { .. }));
    harness.set_now(MONDAY_15H + 40.0 + ENROLMENT_WAIT_S);
    let expired = WaitState::Expired { player_id: kid.clone(), until: MONDAY_15H + 40.0 + ENROLMENT_WAIT_S };
    assert_eq!(wait_state(&harness, &api).await, Some(expired));

    // A third one is stopped: the next cartridge stays unknown.
    harness.send(api.call(Method::POST, &format!("/api/admin/players/{kid}/wait"))).await;
    assert_eq!(harness.send(api.call(Method::DELETE, "/api/admin/wait")).await.status(), 204);
    assert_eq!(wait_state(&harness, &api).await, None);
    read_unknown(&harness, &console.token, "b2b2", harness.now() + 5.0).await;
    assert_eq!(dashboard(&harness, &api).await.unknown_cartridges[0].uid, uid("b2b2"));
    refused(&harness, api.call(Method::POST, "/api/admin/players/p_nobody/wait"), StatusCode::NOT_FOUND).await;
}

#[tokio::test]
async fn console_tokens() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let api = harness.api_login().await;
    let created = harness.send(api.send(Method::POST, "/api/admin/consoles", &NewConsole { name: " gk3000 ".to_owned() })).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let token: ConsoleToken = body_json(created).await;
    assert_eq!(token.service_url, "https://gamekid.example");
    let heartbeat = SegmentsRequest { epoch: "e_1".to_owned(), segments: vec![], unknown_cartridge: None, status: None };
    assert_eq!(harness.console_sends(&token.token, &heartbeat).await, 200);
    let same_name = api.send(Method::POST, "/api/admin/consoles", &NewConsole { name: "gk3000".to_owned() });
    refused(&harness, same_name, StatusCode::CONFLICT).await;

    // A new token replaces the old one.
    let path = format!("/api/admin/consoles/{}/token", token.device_id);
    let renewed: ConsoleToken = body_json(harness.send(api.call(Method::POST, &path)).await).await;
    assert_eq!(renewed.device_id, token.device_id);
    assert_eq!(harness.console_sends(&token.token, &heartbeat).await, StatusCode::UNAUTHORIZED);
    let batch = SegmentsRequest { segments: vec![segment(1, play(&family.kid, MONDAY_15H - HOUR, 10.0))], ..heartbeat.clone() };
    assert_eq!(harness.console_sends(&renewed.token, &batch).await, 200);
    let list: ConsoleList = body_json(harness.send(api.call(Method::GET, "/api/admin/consoles")).await).await;
    assert_eq!(list.consoles.len(), 1);
    assert!(list.consoles[0].has_token);
    assert_eq!((list.epochs[0].acked_seq, list.epochs[0].highest_seq), (1, 1));

    // Revoked: locked out.
    assert_eq!(harness.send(api.call(Method::DELETE, &path)).await.status(), 204);
    assert_eq!(harness.console_sends(&renewed.token, &heartbeat).await, StatusCode::UNAUTHORIZED);
    let list: ConsoleList = body_json(harness.send(api.call(Method::GET, "/api/admin/consoles")).await).await;
    assert!(!list.consoles[0].has_token);
    refused(&harness, api.call(Method::POST, "/api/admin/consoles/d_nobody/token"), StatusCode::NOT_FOUND).await;
}

#[tokio::test]
async fn history_reports_and_settings() {
    // The service starts a day before Monday, so that the week's report is due.
    let harness = Harness::new(MONDAY_15H - DAY);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let api = harness.api_login().await;
    let batch = SegmentsRequest {
        epoch: "e_1".to_owned(),
        segments: vec![
            segment(1, play(&family.kid, MONDAY_15H - DAY + HOUR, 10.0)),
            segment(2, play(&family.kid, MONDAY_15H, 15.0)),
            segment(3, play(&family.parent, MONDAY_15H + HOUR, 30.0)),
        ],
        unknown_cartridge: None,
        status: None,
    };
    harness.set_now(MONDAY_15H + 2.0 * HOUR);
    assert_eq!(harness.console_sends(&console.token, &batch).await, 200);

    let history: History = body_json(harness.send(api.call(Method::GET, "/api/admin/history")).await).await;
    let days: Vec<(String, f64, usize)> =
        history.days.iter().map(|day| (day.day.to_string(), day.played_s, day.plays.len())).collect();
    assert_eq!(days, vec![("2027-01-11".to_owned(), 45.0 * MINUTE, 2), ("2027-01-10".to_owned(), 10.0 * MINUTE, 1)]);
    let latest = &history.days[0].plays[0];
    assert_eq!((latest.player.as_str(), latest.console.as_str(), latest.play.start), ("Parent", "gk2000", MONDAY_15H + HOUR));
    let kid_only: History =
        body_json(harness.send(api.call(Method::GET, &format!("/api/admin/history?days=1&player={}", family.kid))).await).await;
    assert_eq!(kid_only.days.len(), 1);
    assert_eq!(kid_only.days[0].plays.len(), 1);
    refused(&harness, api.call(Method::GET, "/api/admin/history?days=0"), StatusCode::BAD_REQUEST).await;
    refused(&harness, api.call(Method::GET, "/api/admin/history?days=93"), StatusCode::BAD_REQUEST).await;

    // Reports.
    let empty: ReportList = body_json(harness.send(api.call(Method::GET, "/api/admin/reports")).await).await;
    assert_eq!(empty.reports, vec![]);
    harness.set_now(MONDAY_15H + 6.0 * DAY + 5.0 * HOUR + MINUTE);
    let id = report::generate_due(&harness.app).unwrap().expect("a report is due");
    let list: ReportList = body_json(harness.send(api.call(Method::GET, "/api/admin/reports")).await).await;
    assert_eq!(list.reports.iter().map(|report| report.id).collect::<Vec<_>>(), vec![id]);
    let full: FullReport = body_json(harness.send(api.call(Method::GET, &format!("/api/admin/reports/{id}"))).await).await;
    assert_eq!(full.summary, list.reports[0]);
    let kid = full.body.players.iter().find(|player| player.player_id == family.kid).unwrap();
    assert_eq!(kid.total_s, 15.0 * MINUTE);
    refused(&harness, api.call(Method::GET, "/api/admin/reports/999"), StatusCode::NOT_FOUND).await;
    refused(&harness, api.call(Method::GET, "/api/admin/reports/latest"), StatusCode::BAD_REQUEST).await;

    // Settings.
    let settings: Settings = body_json(harness.send(api.call(Method::GET, "/api/admin/settings")).await).await;
    assert_eq!(settings.report_at, "sun 20:00");
    assert!(settings.is_mqtt_enabled);
    assert_eq!(settings.play.idle_lock_min, 10);
    let new = PlaySettings { day_start: "05:30".parse().unwrap(), idle_lock_min: 7, timezone: "Europe/Paris".to_owned() };
    assert_eq!(harness.send(api.send(Method::PUT, "/api/admin/settings", &new)).await.status(), 204);
    let configuration = harness.app.store().configuration().unwrap();
    assert_eq!((configuration.day_start.to_string(), configuration.idle_lock_min), ("05:30".to_owned(), 7));
    assert_eq!(dashboard(&harness, &api).await.timezone, "Europe/Paris");
    let no_idle_lock = PlaySettings { idle_lock_min: 0, ..new.clone() };
    refused(&harness, api.send(Method::PUT, "/api/admin/settings", &no_idle_lock), StatusCode::BAD_REQUEST).await;
    let mars = PlaySettings { timezone: "Mars/Olympus".to_owned(), ..new };
    refused(&harness, api.send(Method::PUT, "/api/admin/settings", &mars), StatusCode::BAD_REQUEST).await;
    let bad_day_start = json!({"day_start": "5h", "idle_lock_min": 7, "timezone": "Europe/Paris"});
    let message = refused(&harness, api.send(Method::PUT, "/api/admin/settings", &bad_day_start), StatusCode::UNPROCESSABLE_ENTITY).await;
    assert!(message.contains("not HH:MM"), "{message}");
}
