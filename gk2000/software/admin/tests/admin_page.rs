//! The parents' page: login, CSRF, edits and their validation, import.

mod common;

use axum::body::Body;
use axum::http::{Request, header};
use common::{Harness, MONDAY_15H, body_text};
use gamekid_admin::{import, store};
use gamekid_admin::store::EditError;
use gamekid_core::{CapKind, CartridgeUid, PlayerId, Problem};

#[tokio::test]
async fn login_is_required_and_checked() {
    let harness = Harness::new(MONDAY_15H);
    let anonymous = harness.send(Request::get("/").body(Body::empty()).unwrap()).await;
    assert_eq!(anonymous.headers()[header::LOCATION], "/login");
    let wrong = harness
        .send(
            Request::post("/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("password=wrong"))
                .unwrap(),
        )
        .await;
    assert_eq!(wrong.status(), 200);
    assert!(wrong.headers().get(header::SET_COOKIE).is_none());
    assert!(body_text(wrong).await.contains("Wrong password"));
    let login = harness.login().await;
    let page = harness.send(login.get("/")).await;
    assert_eq!(page.status(), 200);
    assert_eq!(page.headers()["x-frame-options"], "DENY");
    assert!(harness.send(Request::get("/healthz").body(Body::empty()).unwrap()).await.status().is_success());
}

#[tokio::test]
async fn forms_need_the_csrf_token() {
    let harness = Harness::new(MONDAY_15H);
    let login = harness.login().await;
    let forged = Request::post("/players")
        .header(header::COOKIE, &login.cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("csrf=forged&name=Mallory&colour=%23000000&unlimited=on"))
        .unwrap();
    assert_eq!(harness.send(forged).await.status(), 403);
    assert_eq!(harness.app.store().players().unwrap(), vec![]);
}

#[tokio::test]
async fn players_cartridges_and_consoles_from_the_page() {
    let harness = Harness::new(MONDAY_15H);
    let login = harness.login().await;
    let created = harness.send(login.post("/players", "name=Parent&colour=%23c8a03c&unlimited=on&cartridge=typed&typed_uid=C0%3AC0")).await;
    assert_eq!(created.status(), 303);
    let created = harness
        .send(login.post("/players", "name=Kid&colour=%239a5cc8&session_min=30&daily_min=60&wait_min=20"))
        .await;
    let location = created.headers()[header::LOCATION].to_str().unwrap().to_owned();
    let kid_id = location.trim_start_matches("/players/").split('?').next().unwrap().to_owned();
    let players = harness.app.store().players().unwrap();
    let named = |name: &str| players.iter().find(|player| player.name == name).unwrap();
    assert_eq!(named("Parent").cartridges, vec![CartridgeUid("c0c0".to_owned())], "typed UIDs are normalized");
    assert_eq!(named("Kid").caps.unwrap().daily_min, 60);

    // Out-of-range caps are refused with a message.
    let refused = harness
        .send(login.post(&format!("/players/{kid_id}"), "name=Kid&colour=%239a5cc8&session_min=0&daily_min=60&wait_min=20"))
        .await;
    assert!(refused.headers()[header::LOCATION].to_str().unwrap().contains("error="));
    // Any player can become unlimited, and capped again.
    let kid = PlayerId(kid_id.clone());
    let caps_of = |harness: &Harness| harness.app.store().configuration().unwrap().player(&kid).unwrap().caps;
    harness.send(login.post(&format!("/players/{kid_id}"), "name=Kid&colour=%239a5cc8&unlimited=on&session_min=30&daily_min=60&wait_min=20")).await;
    assert_eq!(caps_of(&harness), None);
    harness.send(login.post(&format!("/players/{kid_id}"), "name=Kid&colour=%239a5cc8&session_min=25&daily_min=50&wait_min=15")).await;
    assert_eq!(caps_of(&harness).map(|caps| caps.session_min), Some(25));

    // The unknown cartridge that a console saw, given to the kid in one click.
    let console = harness.add_console("gk2000");
    let request = serde_json::json!({"epoch": "e_1", "unknown_cartridge": {"uid": "a1a1", "seen_at": MONDAY_15H - 42.0}});
    harness
        .send(
            Request::post("/api/device/segments")
                .header(header::AUTHORIZATION, format!("Bearer {}", console.token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(request.to_string()))
                .unwrap(),
        )
        .await;
    let dashboard = body_text(harness.send(login.get("/")).await).await;
    assert!(dashboard.contains("Unknown cartridge <code>a1a1</code>"), "{dashboard}");
    assert!(dashboard.contains("seen 42 s ago on gk2000"));
    let assigned = harness.send(login.post("/cartridges/assign", &format!("uid=a1a1&player_id={kid_id}&back=/"))).await;
    assert!(assigned.headers()[header::LOCATION].to_str().unwrap().contains("notice="));
    assert!(!body_text(harness.send(login.get("/")).await).await.contains("Unknown cartridge"));
    // A UID belongs to one player only.
    let taken = harness.send(login.post("/cartridges/assign", "uid=a1a1&player_id=nobody&back=//evil.example")).await;
    assert!(taken.headers()[header::LOCATION].to_str().unwrap().starts_with("/?error="), "local redirects only");

    // Reset the day, then remove the kid.
    harness.send(login.post(&format!("/players/{kid_id}/reset"), "")).await;
    let page = body_text(harness.send(login.get(&format!("/players/{kid_id}"))).await).await;
    assert!(!page.contains("is the last player"));
    assert_eq!(harness.app.store().configuration().unwrap().player(&kid).unwrap().reset_at, Some(MONDAY_15H));
    harness.send(login.post(&format!("/players/{kid_id}/remove"), "")).await;
    let configuration = harness.app.store().configuration().unwrap();
    assert!(configuration.player(&kid).is_none());
    assert_eq!(harness.app.store().player_names().unwrap()[&kid], "Kid", "the name stays for history");

    // A console token is shown once.
    let token_page = body_text(harness.send(login.post("/consoles", "name=gk3000")).await).await;
    assert!(token_page.contains("token = \""));
    let consoles = body_text(harness.send(login.get("/consoles")).await).await;
    assert!(consoles.contains("gk3000"));
    assert_eq!(harness.send(login.get("/history")).await.status(), 200);
    assert_eq!(harness.send(login.get("/settings")).await.status(), 200);
}

/// Reports, as `console`, that it read the unknown cartridge `uid` at `seen_at` (its clock).
async fn report_unknown(harness: &Harness, token: &str, uid: &str, seen_at: f64) {
    let request = serde_json::json!({"epoch": "e_1", "unknown_cartridge": {"uid": uid, "seen_at": seen_at}});
    let response = harness
        .send(
            Request::post("/api/device/segments")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(request.to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 200);
}

fn location(response: &axum::http::Response<Body>) -> String {
    response.headers()[header::LOCATION].to_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_new_player_gets_the_next_cartridge_that_a_console_reads() {
    let harness = Harness::new(MONDAY_15H);
    let login = harness.login().await;
    let console = harness.add_console("gk2000");
    // A cartridge read before the parent asks is not "the next one".
    report_unknown(&harness, &console.token, "b0b0", MONDAY_15H - 30.0).await;
    let new_page = body_text(harness.send(login.get("/players/new")).await).await;
    assert!(new_page.contains("value=\"seen:b0b0\" >"), "listed, not ticked: {new_page}");
    assert!(new_page.contains("value=\"next\" checked"));

    let created = harness.send(login.post("/players", "name=Kid&colour=%239a5cc8&session_min=30&daily_min=60&wait_min=20&cartridge=next")).await;
    let wait_path = location(&created);
    assert!(wait_path.ends_with("/wait"), "{wait_path}");
    let kid = PlayerId(wait_path.trim_start_matches("/players/").trim_end_matches("/wait").to_owned());
    let waiting = body_text(harness.send(login.get(&wait_path)).await).await;
    assert!(waiting.contains("http-equiv=\"refresh\""));
    assert!(body_text(harness.send(login.get("/")).await).await.contains("Waiting for"));

    report_unknown(&harness, &console.token, "b0b0", MONDAY_15H - 30.0).await;
    assert_eq!(harness.app.store().configuration().unwrap().player(&kid).unwrap().cartridges, vec![]);
    harness.set_now(MONDAY_15H + 40.0);
    report_unknown(&harness, &console.token, "B1B1", MONDAY_15H + 35.0).await;
    let configuration = harness.app.store().configuration().unwrap();
    assert_eq!(configuration.player(&kid).unwrap().cartridges, vec![CartridgeUid("b1b1".to_owned())]);
    let done = harness.send(login.get(&wait_path)).await;
    assert!(location(&done).contains("notice=Cartridge+b1b1+is+now+Kid"), "{}", location(&done));
    // The wait is over: a later cartridge stays unknown.
    report_unknown(&harness, &console.token, "b2b2", MONDAY_15H + 50.0).await;
    let overview = harness.app.overview().unwrap();
    let unknown: Vec<&str> = overview.unknown_cartridges().iter().map(|unknown| unknown.sighting.uid.as_str()).collect();
    assert_eq!(unknown, vec!["b2b2"]);
    assert!(!body_text(harness.send(login.get("/")).await).await.contains("Waiting for"));
}

#[tokio::test]
async fn a_wait_ends_after_its_window_or_when_stopped() {
    let harness = Harness::new(MONDAY_15H);
    let login = harness.login().await;
    let console = harness.add_console("gk2000");
    let kid = harness.add_player("Kid", None, "a1a1");
    let wait_path = format!("/players/{kid}/wait");
    assert_eq!(location(&harness.send(login.post(&wait_path, "")).await), wait_path);
    harness.set_now(MONDAY_15H + store::ENROLMENT_WAIT_S + 1.0);
    report_unknown(&harness, &console.token, "b1b1", MONDAY_15H + store::ENROLMENT_WAIT_S).await;
    assert_eq!(harness.app.store().configuration().unwrap().player(&kid).unwrap().cartridges.len(), 1);
    assert!(location(&harness.send(login.get(&wait_path)).await).contains("error="));
    assert_eq!(harness.app.store().wait().unwrap(), None);

    harness.send(login.post(&wait_path, "")).await;
    harness.send(login.post("/wait/stop", "back=/")).await;
    report_unknown(&harness, &console.token, "b2b2", MONDAY_15H + store::ENROLMENT_WAIT_S + 5.0).await;
    assert_eq!(harness.app.store().configuration().unwrap().player(&kid).unwrap().cartridges.len(), 1);

    // A removed player's wait goes with them.
    harness.send(login.post(&wait_path, "")).await;
    harness.send(login.post(&format!("/players/{kid}/remove"), "")).await;
    assert_eq!(harness.app.store().wait().unwrap(), None);
}

#[tokio::test]
async fn edits_keep_the_configuration_valid() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let mut store = harness.app.store();
    let rev = store.configuration().unwrap().rev;
    assert!(matches!(
        store.set_cap(&family.kid, CapKind::Wait, 1441),
        Err(EditError::Invalid(problems)) if matches!(problems.as_slice(), [Problem::CapOutOfRange { .. }])
    ));
    assert!(matches!(store.set_cap(&family.parent, CapKind::Wait, 10), Err(EditError::BadInput(_))));
    assert!(matches!(
        store.assign_cartridge(&CartridgeUid("a1a1".to_owned()), &family.parent),
        Err(EditError::CartridgeTaken { owner, .. }) if owner == "Kid"
    ));
    assert!(matches!(store.assign_cartridge(&CartridgeUid("xyz".to_owned()), &family.parent), Err(EditError::BadInput(_))));
    let mut settings = store.settings().unwrap();
    settings.timezone = "Mars/Olympus".to_owned();
    assert!(matches!(store.set_settings(&settings), Err(EditError::Invalid(_))));
    assert_eq!(store.configuration().unwrap().rev, rev, "refused edits change nothing");
    store.set_cap(&family.kid, CapKind::Wait, 25).unwrap();
    assert_ne!(store.configuration().unwrap().rev, rev);
    // Any player may be unlimited, or none.
    store.unassign_cartridge(&CartridgeUid("c0c0".to_owned())).unwrap();
    store.remove_player(&family.parent, MONDAY_15H).unwrap();
}

#[test]
fn import_takes_every_player() {
    let harness = Harness::new(MONDAY_15H);
    let text = r#"
day_start = "05:30"
idle_lock_min = 7

[players.Alpha]
colour = [150, 92, 200]
cartridges = ["04A1B2C3"]
caps = { session = 5, daily = 10, wait = 60 }

[players.Bravo]
colour = [52, 116, 206]
cartridges = []
caps = { session = 15, daily = 45, wait = 30 }

[players.Grownup]
colour = [200, 160, 60]
cartridges = ["0d0e0f10"]
"#;
    let summary = import::import(&mut harness.app.store(), text, MONDAY_15H).unwrap();
    assert_eq!(summary.imported, vec!["Alpha", "Bravo", "Grownup"]);
    assert_eq!(summary.problems, vec![]);
    let configuration = harness.app.store().configuration().unwrap();
    assert_eq!(configuration.day_start.to_string(), "05:30");
    assert_eq!(configuration.idle_lock_min, 7);
    assert_eq!(configuration.players.len(), 3);
    let grownup = configuration.players.iter().find(|player| player.name == "Grownup").unwrap();
    assert_eq!((grownup.caps, grownup.cartridges.clone()), (None, vec![CartridgeUid("0d0e0f10".to_owned())]));
    let alpha = &configuration.players.iter().find(|player| player.name == "Alpha").unwrap();
    assert_eq!(alpha.cartridges, vec![CartridgeUid("04a1b2c3".to_owned())]);
    assert_eq!(alpha.caps.unwrap().wait_min, 60);
    // Running it again adds nobody.
    let again = import::import(&mut harness.app.store(), text, MONDAY_15H).unwrap();
    assert_eq!(again.skipped_existing, vec!["Alpha", "Bravo", "Grownup"]);
}
