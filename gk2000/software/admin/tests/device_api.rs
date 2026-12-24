//! The console API: token auth, config long-poll, segment upserts and acks.

mod common;

use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, header};
use common::{DAY, Harness, MINUTE, MONDAY_15H, body_json, play, segment};
use gamekid_admin::app::Change;
use gamekid_core::{Document, Segment, SegmentsRequest, SegmentsResponse, Status, UnknownCartridge};

fn config_request(token: &str, query: &str) -> Request<Body> {
    Request::get(format!("/api/device/config{query}"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
}

fn segments_request(token: &str, request: &SegmentsRequest) -> Request<Body> {
    Request::post("/api/device/segments")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_string(request).unwrap()))
        .unwrap()
}

fn batch(epoch: &str, segments: Vec<Segment>) -> SegmentsRequest {
    SegmentsRequest { epoch: epoch.to_owned(), segments, unknown_cartridge: None, status: None }
}

async fn post(harness: &Harness, token: &str, request: &SegmentsRequest) -> u64 {
    let response = harness.send(segments_request(token, request)).await;
    assert_eq!(response.status(), 200);
    body_json::<SegmentsResponse>(response).await.acked_seq
}

#[tokio::test]
async fn tokens_identify_consoles() {
    let harness = Harness::new(MONDAY_15H);
    harness.family();
    let console = harness.add_console("gk2000");
    assert_eq!(harness.send(Request::get("/api/device/config").body(Body::empty()).unwrap()).await.status(), 401);
    assert_eq!(harness.send(config_request("not-a-token", "")).await.status(), 401);
    assert_eq!(harness.send(config_request(&console.token, "")).await.status(), 200);

    // A console token doesn't open the admin page.
    let admin = Request::get("/").header(header::AUTHORIZATION, format!("Bearer {}", console.token)).body(Body::empty()).unwrap();
    assert_eq!(harness.send(admin).await.headers()[header::LOCATION], "/login");

    // A new token replaces the old one; revoking locks the console out.
    let renewed = harness.app.store().renew_token(&console.device_id, MONDAY_15H).unwrap();
    assert_eq!(renewed.device_id, console.device_id);
    assert_eq!(harness.send(config_request(&console.token, "")).await.status(), 401);
    assert_eq!(harness.send(config_request(&renewed.token, "")).await.status(), 200);
    harness.app.store().revoke_tokens(&console.device_id, MONDAY_15H).unwrap();
    assert_eq!(harness.send(config_request(&renewed.token, "")).await.status(), 401);
}

#[tokio::test]
async fn config_without_or_with_an_old_rev_answers_at_once() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let document: Document = body_json(harness.send(config_request(&console.token, "")).await).await;
    assert_eq!(document.timezone, "America/New_York");
    assert_eq!(document.day_start.to_string(), "04:00");
    assert_eq!(document.players.len(), 2);
    assert_eq!(document.player(&family.kid).unwrap().cartridges[0].0, "a1a1");
    assert_eq!(document.problems(), vec![]);

    let started = Instant::now();
    let old = harness.send(config_request(&console.token, &format!("?rev={}&wait=30", document.rev - 1))).await;
    assert_eq!(old.status(), 200);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[tokio::test]
async fn long_poll_times_out_with_204() {
    let harness = Harness::new(MONDAY_15H);
    harness.family();
    let console = harness.add_console("gk2000");
    let document: Document = body_json(harness.send(config_request(&console.token, "")).await).await;
    let started = Instant::now();
    let response = harness.send(config_request(&console.token, &format!("?rev={}&wait=1", document.rev))).await;
    assert_eq!(response.status(), 204);
    assert!(started.elapsed() >= Duration::from_millis(900));
}

#[tokio::test]
async fn long_poll_returns_on_an_edit() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let document: Document = body_json(harness.send(config_request(&console.token, "")).await).await;
    let app = harness.app.clone();
    let kid = family.kid.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        app.store().reset_day(&kid, MONDAY_15H).unwrap();
        app.changed(Change::Configuration);
    });
    let started = Instant::now();
    let response = harness.send(config_request(&console.token, &format!("?rev={}&wait=30", document.rev))).await;
    assert_eq!(response.status(), 200);
    assert!(started.elapsed() < Duration::from_secs(5));
    let changed: Document = body_json(response).await;
    assert_ne!(changed.rev, document.rev);
    assert_eq!(changed.player(&family.kid).unwrap().reset_at, Some(MONDAY_15H));
}

#[tokio::test]
async fn other_consoles_play_wakes_the_long_poll_but_own_play_does_not() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let here = harness.add_console("gk2000");
    let there = harness.add_console("gk3000");
    let document: Document = body_json(harness.send(config_request(&here.token, "")).await).await;

    // Own play: the document for this console doesn't change.
    post(&harness, &here.token, &batch("e_here", vec![segment(1, play(&family.kid, MONDAY_15H - 30.0 * MINUTE, 10.0))])).await;
    let response = harness.send(config_request(&here.token, &format!("?rev={}&wait=1", document.rev))).await;
    assert_eq!(response.status(), 204);

    // The other console's play does, while the request waits.
    let app = harness.app.clone();
    let token = there.token.clone();
    let kid = family.kid.clone();
    let waiting = tokio::spawn({
        let app = app.clone();
        let token = here.token.clone();
        let rev = document.rev;
        async move {
            let router = gamekid_admin::router(app);
            tower::ServiceExt::oneshot(router, config_request(&token, &format!("?rev={rev}&wait=30"))).await.unwrap()
        }
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut open = play(&kid, MONDAY_15H - 5.0 * MINUTE, 5.0);
    open.is_open = true;
    let router = gamekid_admin::router(app.clone());
    tower::ServiceExt::oneshot(router, segments_request(&token, &batch("e_there", vec![segment(7, open.clone())]))).await.unwrap();
    let response = tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap();
    assert_eq!(response.status(), 200);
    let changed: Document = body_json(response).await;
    assert_eq!(changed.remote_play.len(), 1);
    let remote = &changed.remote_play[0];
    assert_eq!(remote.device, "gk3000");
    assert_eq!(remote.play, open);
    assert!(remote.key.ends_with("/e_there/7"));

    // The open segment grows: same key, new rev.
    open.end += MINUTE;
    open.played_s += MINUTE;
    post(&harness, &there.token, &batch("e_there", vec![segment(7, open.clone())])).await;
    let grown: Document = body_json(harness.send(config_request(&here.token, &format!("?rev={}", changed.rev))).await).await;
    assert_ne!(grown.rev, changed.rev);
    assert_eq!(grown.remote_play[0].key, remote.key);
    assert_eq!(grown.remote_play[0].play.end, open.end);

    // Play older than 48 h is not sent.
    harness.set_now(MONDAY_15H + 3.0 * DAY);
    let later: Document = body_json(harness.send(config_request(&here.token, "")).await).await;
    assert_eq!(later.remote_play, vec![]);
}

#[tokio::test]
async fn upserts_are_idempotent_and_ack_the_contiguous_run() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let first = segment(1, play(&family.kid, MONDAY_15H - 60.0 * MINUTE, 10.0));
    let second = segment(2, play(&family.kid, MONDAY_15H - 40.0 * MINUTE, 10.0));
    let fourth = segment(4, play(&family.kid, MONDAY_15H - 10.0 * MINUTE, 5.0));
    let third = segment(3, play(&family.kid, MONDAY_15H - 20.0 * MINUTE, 5.0));

    assert_eq!(post(&harness, &console.token, &batch("e_1", vec![])).await, 0);
    assert_eq!(post(&harness, &console.token, &batch("e_1", vec![second.clone(), first.clone()])).await, 2);
    let other = harness.add_console("other").device_id;
    let rev = harness.app.store().device_rev(&other, MONDAY_15H).unwrap();
    assert_eq!(post(&harness, &console.token, &batch("e_1", vec![first.clone(), second.clone()])).await, 2);
    assert_eq!(harness.app.store().device_rev(&other, MONDAY_15H).unwrap(), rev, "a repeat changes nothing");

    assert_eq!(post(&harness, &console.token, &batch("e_1", vec![fourth.clone()])).await, 2, "gap at 3");
    assert_eq!(post(&harness, &console.token, &batch("e_1", vec![third, fourth])).await, 4);
    // A new epoch (wiped console) has its own seqs.
    assert_eq!(post(&harness, &console.token, &batch("e_2", vec![segment(1, play(&family.kid, MONDAY_15H, 1.0))])).await, 1);
    assert_eq!(post(&harness, &console.token, &batch("e_1", vec![])).await, 4, "heartbeat");

    let held = harness.app.store().plays_ending_after(0.0).unwrap();
    assert_eq!(held.len(), 5);
    assert_eq!(held.iter().map(|stored| stored.play.played_s).sum::<f64>(), 31.0 * MINUTE);
}

#[tokio::test]
async fn an_open_segment_keeps_its_latest_version() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let mut open = play(&family.kid, MONDAY_15H - 10.0 * MINUTE, 5.0);
    open.is_open = true;
    let mut longer = open.clone();
    longer.end += 2.0 * MINUTE;
    longer.played_s += 2.0 * MINUTE;
    let mut closed = longer.clone();
    closed.is_open = false;
    post(&harness, &console.token, &batch("e_1", vec![segment(1, open.clone())])).await;
    post(&harness, &console.token, &batch("e_1", vec![segment(1, closed.clone())])).await;
    // Earlier versions sent late (out of order) don't win.
    post(&harness, &console.token, &batch("e_1", vec![segment(1, open), segment(1, longer)])).await;
    let held = harness.app.store().plays_ending_after(0.0).unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].play, closed);
}

#[tokio::test]
async fn gaps_older_than_the_console_keeps_are_skipped() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    // Restored from an old backup: seq 1 is lost, and the console pruned it (older than 60 days).
    let old = vec![
        segment(2, play(&family.kid, MONDAY_15H - 70.0 * DAY, 5.0)),
        segment(3, play(&family.kid, MONDAY_15H - 65.0 * DAY, 5.0)),
        segment(5, play(&family.kid, MONDAY_15H - DAY, 5.0)),
    ];
    assert_eq!(post(&harness, &console.token, &batch("e_1", old)).await, 3, "seq 4 is recent: wait for it");
}

#[tokio::test]
async fn contact_status_and_unknown_cartridge_are_recorded() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let console = harness.add_console("gk2000");
    let request = SegmentsRequest {
        epoch: "e_1".to_owned(),
        segments: vec![],
        unknown_cartridge: Some(UnknownCartridge {
            uid: gamekid_core::CartridgeUid("b2b2b2b2".to_owned()),
            seen_at: MONDAY_15H + 40.0 - 42.0,
        }),
        status: Some(Status {
            playing: Some(family.kid.clone()),
            clock: Some(MONDAY_15H + 40.0),
            config_rev: Some(3),
            config_error: None,
        }),
    };
    let response = harness
        .send(
            Request::post("/api/device/segments")
                .header(header::AUTHORIZATION, format!("Bearer {}", console.token))
                .header("x-device-time", (MONDAY_15H + 40.0).to_string())
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_string(&request).unwrap()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 200);
    let overview = harness.app.overview().unwrap();
    let device = &overview.devices[0];
    assert_eq!(device.last_seen, Some(MONDAY_15H));
    assert_eq!(device.skew_s, Some(40.0));
    assert_eq!(device.status.as_ref().unwrap().config_rev, Some(3));
    let unknown = overview.unknown_cartridges();
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].sighting.uid.0, "b2b2b2b2");
    let kid = overview.players.iter().find(|view| view.player.id == family.kid).unwrap();
    assert_eq!(kid.playing_on.as_deref(), Some("gk2000"));

    // Once assigned, it is no longer unknown.
    let uid = unknown[0].sighting.uid.clone();
    harness.app.store().assign_cartridge(&uid, &family.kid).unwrap();
    assert_eq!(harness.app.overview().unwrap().unknown_cartridges().len(), 0);
    // A stale status no longer counts as playing.
    harness.set_now(MONDAY_15H + 10.0 * MINUTE);
    let overview = harness.app.overview().unwrap();
    assert!(overview.players.iter().all(|view| view.playing_on.is_none()));
}

#[tokio::test]
async fn bad_json_is_refused() {
    let harness = Harness::new(MONDAY_15H);
    harness.family();
    let console = harness.add_console("gk2000");
    let response = harness
        .send(
            Request::post("/api/device/segments")
                .header(header::AUTHORIZATION, format!("Bearer {}", console.token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{\"segments\": []}"))
                .unwrap(),
        )
        .await;
    assert!(response.status().is_client_error());
}
