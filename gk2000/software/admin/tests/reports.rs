//! Weekly reports: schedule, content, offline consoles, amendment, delivery.

mod common;

use axum::body::Body;
use axum::http::{Request, header};
use common::{DAY, HOUR, Harness, MINUTE, MONDAY_15H, play, segment};
use gamekid_admin::delivery::REPORT_TOPIC;
use gamekid_admin::report::{self, Body as ReportBody, Coverage, Schedule};
use gamekid_core::{Game, GameKind, SegmentsRequest};
use jiff::tz::TimeZone;

/// Sunday 2027-01-17 20:00 EST: the end of the week that starts Sunday 2027-01-10 20:00.
const SUNDAY_20H: f64 = MONDAY_15H + 6.0 * DAY + 5.0 * HOUR;

fn new_york() -> TimeZone {
    TimeZone::get("America/New_York").unwrap()
}

#[test]
fn schedule_moments_follow_local_time() {
    let schedule: Schedule = "sun 20:00".parse().unwrap();
    let tz = new_york();
    assert_eq!(schedule.latest(&tz, SUNDAY_20H), SUNDAY_20H);
    assert_eq!(schedule.latest(&tz, SUNDAY_20H - 1.0), SUNDAY_20H - 7.0 * DAY);
    assert_eq!(schedule.latest(&tz, SUNDAY_20H + 3.0 * DAY), SUNDAY_20H);
    assert_eq!(schedule.previous(&tz, SUNDAY_20H), SUNDAY_20H - 7.0 * DAY);
    // Across the spring DST change (2027-03-14), a week is 167 hours.
    let march_14_20h = 1_805_068_800.0; // 2027-03-15 00:00 UTC = 2027-03-14 20:00 EDT
    assert_eq!(schedule.latest(&tz, march_14_20h + 60.0), march_14_20h);
    assert_eq!(schedule.previous(&tz, march_14_20h), march_14_20h - 167.0 * HOUR);
    assert!("someday 20:00".parse::<Schedule>().is_err());
    assert!("sun 25:00".parse::<Schedule>().is_err());
}

fn segments_request(token: &str, request: &SegmentsRequest) -> Request<Body> {
    Request::post("/api/device/segments")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_string(request).unwrap()))
        .unwrap()
}

fn stored_body(harness: &Harness, id: i64) -> ReportBody {
    serde_json::from_str(&harness.app.store().report(id).unwrap().unwrap().body).unwrap()
}

#[tokio::test]
async fn weekly_report_with_an_offline_console_then_amended() {
    let harness = Harness::new(MONDAY_15H - DAY);
    let family = harness.family();
    let here = harness.add_console("gk2000");
    let there = harness.add_console("gk3000");

    // Monday: two sessions (30 min break >= wait 20) on gk2000, one with two games.
    let mut zelda = play(&family.kid, MONDAY_15H + 10.0 * MINUTE, 10.0);
    zelda.game = Game { kind: GameKind::Steam, id: "1234".to_owned(), name: "Other Game".to_owned() };
    let monday = SegmentsRequest {
        epoch: "e_here".to_owned(),
        segments: vec![
            segment(1, play(&family.kid, MONDAY_15H, 10.0)),
            segment(2, zelda),
            segment(3, play(&family.kid, MONDAY_15H + HOUR, 15.0)),
            segment(4, play(&family.parent, MONDAY_15H + 2.0 * HOUR, 45.0)),
        ],
        unknown_cartridge: None,
        status: None,
    };
    harness.set_now(MONDAY_15H + 3.0 * HOUR);
    assert_eq!(harness.send(segments_request(&here.token, &monday)).await.status(), 200);
    // gk3000 reports on Wednesday, then goes offline.
    let wednesday = MONDAY_15H + 2.0 * DAY;
    harness.set_now(wednesday);
    let heartbeat = SegmentsRequest { epoch: "e_there".to_owned(), segments: vec![], unknown_cartridge: None, status: None };
    assert_eq!(harness.send(segments_request(&there.token, &heartbeat)).await.status(), 200);
    // gk2000 is heard from after the week ends.
    harness.set_now(SUNDAY_20H + MINUTE);
    let heartbeat_here = SegmentsRequest { epoch: "e_here".to_owned(), ..heartbeat.clone() };
    assert_eq!(harness.send(segments_request(&here.token, &heartbeat_here)).await.status(), 200);
    harness.broker.take();

    let id = report::generate_due(&harness.app).unwrap().expect("a report is due");
    assert_eq!(report::generate_due(&harness.app).unwrap(), None, "made once");
    let stored = harness.app.store().report(id).unwrap().unwrap();
    assert_eq!((stored.window_start, stored.window_end), (SUNDAY_20H - 7.0 * DAY, SUNDAY_20H));
    let body = stored_body(&harness, id);
    let kid = body.players.iter().find(|player| player.player_id == family.kid).unwrap();
    assert_eq!(kid.total_s, 35.0 * MINUTE);
    assert_eq!(kid.games.iter().map(|game| (game.name.as_str(), game.played_s)).collect::<Vec<_>>(), vec![
        ("Test Game", 25.0 * MINUTE),
        ("Other Game", 10.0 * MINUTE)
    ]);
    assert_eq!(kid.days.len(), 1);
    assert_eq!(kid.days[0].day.to_string(), "2027-01-11");
    let sessions = &kid.days[0].sessions;
    assert_eq!(sessions.len(), 2);
    assert_eq!((sessions[0].start, sessions[0].end, sessions[0].played_s), (MONDAY_15H, MONDAY_15H + 20.0 * MINUTE, 20.0 * MINUTE));
    assert_eq!(sessions[0].games, vec!["Test Game", "Other Game"]);
    // An unlimited player's play is reported like anyone's.
    let parent = body.players.iter().find(|player| player.player_id == family.parent).unwrap();
    assert_eq!(parent.total_s, 45.0 * MINUTE);
    assert_eq!(parent.days[0].sessions.len(), 1);
    let coverage: Vec<(&str, &Coverage)> = body.consoles.iter().map(|console| (console.name.as_str(), &console.coverage)).collect();
    assert_eq!(coverage, vec![("gk2000", &Coverage::Complete), ("gk3000", &Coverage::MissingSince { last_seen: wednesday })]);

    // Delivery: one MQTT message, not retained, with the summary and the link.
    report::deliver_pending(&harness.app).unwrap();
    report::deliver_pending(&harness.app).unwrap();
    let sent: Vec<_> = harness.broker.take().into_iter().filter(|message| message.topic == REPORT_TOPIC).collect();
    assert_eq!(sent.len(), 1);
    assert!(!sent[0].retain);
    let notification: serde_json::Value = serde_json::from_str(&sent[0].payload).unwrap();
    assert_eq!(notification["title"], "GameKid week Jan 10 to Jan 17");
    assert_eq!(notification["url"], format!("https://gamekid.example/reports/{id}"));
    let message = notification["message"].as_str().unwrap();
    assert!(message.contains("Kid: 35 min (Test Game 25 min, Other Game 10 min)"), "{message}");
    assert!(message.contains("gk3000: last heard Wed Jan 13 15:00, play since then missing"), "{message}");

    // gk3000 comes back with Thursday's play: the report is amended, once.
    harness.set_now(SUNDAY_20H + DAY);
    let late = SegmentsRequest {
        epoch: "e_there".to_owned(),
        segments: vec![segment(1, play(&family.kid, MONDAY_15H + 3.0 * DAY, 20.0))],
        unknown_cartridge: None,
        status: None,
    };
    assert_eq!(harness.send(segments_request(&there.token, &late)).await.status(), 200);
    let amended = harness.app.store().report(id).unwrap().unwrap();
    assert_eq!(amended.amended_at, Some(SUNDAY_20H + DAY));
    let body = stored_body(&harness, id);
    let kid = body.players.iter().find(|player| player.player_id == family.kid).unwrap();
    assert_eq!(kid.total_s, 55.0 * MINUTE);
    assert_eq!(kid.days.len(), 2);
    assert!(body.consoles.iter().all(|console| console.coverage == Coverage::Complete));

    harness.set_now(SUNDAY_20H + 2.0 * DAY);
    assert_eq!(harness.send(segments_request(&there.token, &late)).await.status(), 200);
    assert_eq!(harness.app.store().report(id).unwrap().unwrap().amended_at, Some(SUNDAY_20H + DAY), "a repeat changes nothing");
    assert_eq!(harness.broker.take().iter().filter(|message| message.topic == REPORT_TOPIC).count(), 0, "not sent again");
}

#[tokio::test]
async fn reports_are_not_made_for_weeks_before_the_service_existed() {
    let harness = Harness::new(SUNDAY_20H + HOUR);
    harness.family();
    assert_eq!(report::generate_due(&harness.app).unwrap(), None);
    harness.set_now(SUNDAY_20H + 7.0 * DAY);
    assert!(report::generate_due(&harness.app).unwrap().is_some());
}

#[tokio::test]
async fn report_pages_render() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let request = SegmentsRequest {
        epoch: "e_1".to_owned(),
        segments: vec![segment(1, play(&family.kid, MONDAY_15H, 10.0))],
        unknown_cartridge: None,
        status: None,
    };
    harness.send(segments_request(&console.token, &request)).await;
    harness.set_now(SUNDAY_20H + MINUTE);
    let id = report::generate_due(&harness.app).unwrap().unwrap();
    let login = harness.login().await;
    let list = common::body_text(harness.send(login.get("/reports")).await).await;
    assert!(list.contains(&format!("/reports/{id}")));
    let page = common::body_text(harness.send(login.get(&format!("/reports/{id}"))).await).await;
    assert!(page.contains("Kid: 10 min"), "{page}");
    assert!(page.contains("Mon Jan 11"));
    assert!(page.contains("gk2000 was last heard from"));
}
