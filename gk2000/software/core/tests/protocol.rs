//! Reading and validating protocol documents.

use gamekid_core::{
    Availability, CapKind, Caps, CartridgeUid, DayStart, Document, Game, GameKind, Play, PlayDays, Player, PlayerId,
    Problem, SegmentsRequest, sessions,
};

fn valid_document() -> Document {
    Document {
        rev: 3,
        day_start: DayStart::new(4, 0).unwrap(),
        idle_lock_min: 10,
        timezone: "America/New_York".to_owned(),
        players: vec![
            Player {
                id: PlayerId("p_kid".to_owned()),
                name: "Kid".to_owned(),
                caps: Some(Caps { session_min: 30, daily_min: 60, wait_min: 20 }),
                cartridges: vec![CartridgeUid("0a0b".to_owned())],
                ..Default::default()
            },
            Player {
                id: PlayerId("p_parent".to_owned()),
                name: "Parent".to_owned(),
                cartridges: vec![CartridgeUid("0c0d".to_owned())],
                ..Default::default()
            },
        ],
        remote_play: Vec::new(),
        games: None,
    }
}

#[test]
fn reads_the_protocol_example_and_ignores_unknown_fields() {
    let json = r#"{
      "rev": 12, "day_start": "04:00", "idle_lock_min": 10, "timezone": "America/New_York",
      "future_field": {"x": 1},
      "players": [{"id": "p_3f9c2a71", "name": "N", "colour": [150, 92, 200],
                   "caps": {"session_min": 5, "daily_min": 15, "wait_min": 20},
                   "cartridges": ["04a1b2c3"], "reset_at": 1797638400.0,
                   "bonuses": [{"day": "2026-12-24", "minutes": 30}]}],
      "remote_play": [{"key": "gk3000/e_77aa/12", "device": "gk3000", "player_id": "p_3f9c2a71",
                       "start": 1797640000.0, "end": 1797640300, "played_s": 300.0, "is_open": false,
                       "game": {"kind": "pinball", "id": "1055540", "name": "A Short Hike"}}]
    }"#;
    let document: Document = serde_json::from_str(json).unwrap();
    assert_eq!(document.players[0].caps.unwrap().wait_min, 20);
    assert_eq!(document.players[0].reset_at, Some(1_797_638_400.0));
    assert_eq!(document.remote_play[0].play.end, 1_797_640_300.0);
    assert_eq!(document.remote_play[0].play.game.kind, GameKind::Other);
    assert_eq!(document.problems(), vec![]);
}

#[test]
fn reads_a_segments_request() {
    let json = r#"{"epoch": "e_5b1d", "segments": [{"seq": 41, "player_id": "p_1", "start": 1.0, "end": 2.5,
      "played_s": 1.25, "is_open": false, "game": {"kind": "retroarch", "id": "a", "name": "A"}}],
      "unknown_cartridge": {"uid": "a1b2c3d4", "seen_at": 3.0},
      "status": {"playing": null, "clock": 4.0, "config_rev": 12, "config_error": null}}"#;
    let request: SegmentsRequest = serde_json::from_str(json).unwrap();
    assert_eq!(request.segments[0].seq, 41);
    assert_eq!(request.segments[0].play.played_s, 1.25);
    assert_eq!(request.status.unwrap().config_rev, Some(12));
    let heartbeat: SegmentsRequest = serde_json::from_str(r#"{"epoch": "e_1"}"#).unwrap();
    assert_eq!(heartbeat.segments, Vec::new());
}

#[test]
fn day_start_must_be_hh_mm() {
    assert_eq!("04:00".parse::<DayStart>().unwrap(), DayStart::new(4, 0).unwrap());
    assert_eq!("23:59".parse::<DayStart>().unwrap().to_string(), "23:59");
    for bad in ["4:00", "24:00", "12:60", "04-00", "", "04:00:00", "+4:00"] {
        assert!(bad.parse::<DayStart>().is_err(), "{bad}");
    }
    let json = serde_json::to_string(&valid_document()).unwrap().replace("\"04:00\"", "\"4h\"");
    assert!(serde_json::from_str::<Document>(&json).is_err());
}

#[test]
fn a_valid_document_has_no_problems() {
    assert_eq!(valid_document().problems(), Vec::<Problem>::new());
}

#[test]
fn any_number_of_unlimited_players_is_valid() {
    let mut document = valid_document();
    document.players[0].caps = None;
    assert_eq!(document.problems(), vec![]);
    document.players.pop();
    assert_eq!(document.problems(), vec![]);
}

#[test]
fn ids_and_cartridges_are_unique_and_well_formed() {
    let mut document = valid_document();
    document.players[1].id = document.players[0].id.clone();
    document.players[1].cartridges.push(CartridgeUid("0a0b".to_owned()));
    document.players[1].cartridges.push(CartridgeUid("0A0B".to_owned()));
    assert_eq!(
        document.problems(),
        vec![
            Problem::DuplicatePlayer(PlayerId("p_kid".to_owned())),
            Problem::DuplicateCartridge(CartridgeUid("0a0b".to_owned())),
            Problem::MalformedCartridge(CartridgeUid("0A0B".to_owned())),
        ],
    );
}

#[test]
fn caps_are_within_a_day() {
    let mut document = valid_document();
    document.players[0].caps = Some(Caps { session_min: 0, daily_min: 1440, wait_min: 1441 });
    let id = PlayerId("p_kid".to_owned());
    assert_eq!(
        document.problems(),
        vec![
            Problem::CapOutOfRange { player: id.clone(), cap: CapKind::Session, minutes: 0 },
            Problem::CapOutOfRange { player: id, cap: CapKind::Wait, minutes: 1441 },
        ],
    );
}

#[test]
fn timezone_and_ids_are_checked() {
    let mut document = valid_document();
    document.timezone = "Mars/Olympus".to_owned();
    document.players[0].id = PlayerId(String::new());
    assert_eq!(document.problems(), vec![Problem::UnknownTimezone("Mars/Olympus".to_owned()), Problem::EmptyPlayerId]);
}

#[test]
fn play_days_follow_dst() {
    let days = PlayDays::new(DayStart::new(4, 0).unwrap(), "America/New_York").unwrap();
    // 2027-03-14 04:00 EDT = 08:00 UTC; the day before started at 04:00 EST = 09:00 UTC on 03-13.
    let day = days.day_of(1_805_011_200.0 - 1.0);
    assert_eq!(day.to_string(), "2027-03-13");
    assert_eq!(days.start_of(day), 1_804_928_400.0);
    assert_eq!(days.next_start(1_805_011_200.0 - 1.0), 1_805_011_200.0);
    assert_eq!(days.day_of(1_805_011_200.0).to_string(), "2027-03-14");
}

fn play(start: f64, end: f64, played_s: f64) -> Play {
    Play {
        player_id: PlayerId("p_kid".to_owned()),
        start,
        end,
        played_s,
        is_open: false,
        game: Game { kind: GameKind::Retroarch, id: "a".to_owned(), name: "A".to_owned() },
    }
}

#[test]
fn sessions_split_at_long_breaks() {
    let plays = [play(1000.0, 1600.0, 600.0), play(100.0, 400.0, 300.0), play(700.0, 900.0, 150.0)];
    let refs: Vec<&Play> = plays.iter().collect();
    let found = sessions(&refs, 300.0);
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].start, found[0].end, found[0].played_s), (100.0, 400.0, 300.0));
    assert_eq!((found[1].start, found[1].end, found[1].played_s), (700.0, 1600.0, 750.0));
    assert_eq!(found[1].plays, vec![&plays[2], &plays[0]]);
    assert_eq!(sessions(&[], 300.0), Vec::new());
    let _ = Availability::Free;
}

#[test]
fn reads_and_checks_the_enabled_games() {
    let mut document = valid_document();
    document.games = serde_json::from_str(
        r#"[{"kind": "retroarch", "id": "SNES/a.zip", "audience": "everyone", "handover": "continue"},
            {"kind": "steam", "id": "1055540", "audience": ["p_parent"], "handover": "close"}]"#,
    )
    .unwrap();
    assert_eq!(document.problems(), vec![]);
    let games = document.games.as_ref().unwrap();
    let (kid, parent) = (PlayerId("p_kid".to_owned()), PlayerId("p_parent".to_owned()));
    assert!(games[0].access.audience.includes(&kid));
    assert!(games[1].access.audience.includes(&parent) && !games[1].access.audience.includes(&kid));
    let text = serde_json::to_string(&document).unwrap();
    assert_eq!(serde_json::from_str::<Document>(&text).unwrap(), document);

    let mut twice = document.clone();
    twice.games.as_mut().unwrap().push(games[0].clone());
    assert_eq!(twice.problems(), vec![Problem::DuplicateGame(games[0].key.clone())]);
    document.players.pop();
    assert_eq!(
        document.problems(),
        vec![Problem::UnknownGamePlayer { game: document.games.as_ref().unwrap()[1].key.clone(), player: parent }]
    );
}
