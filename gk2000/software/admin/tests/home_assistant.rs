//! Home Assistant over MQTT: message shapes, commands, removal.

mod common;

use common::{Harness, MINUTE, MONDAY_15H};
use gamekid_admin::ha::{self, Command, Message};
use gamekid_core::{Availability, CapKind, Caps, CartridgeUid, Player, PlayerId, Standing};
use serde_json::Value;

fn kid() -> Player {
    Player {
        id: PlayerId("p_0a1b2c3d".to_owned()),
        name: "Kid".to_owned(),
        colour: [1, 2, 3],
        caps: Some(Caps { session_min: 30, daily_min: 60, wait_min: 20 }),
        cartridges: vec![CartridgeUid("a1a1".to_owned())],
        reset_at: None,
    }
}

fn config(messages: &[Message], topic: &str) -> Value {
    let message = messages.iter().find(|message| message.topic == topic).unwrap_or_else(|| panic!("no {topic}"));
    assert!(message.retain, "{topic} is retained");
    serde_json::from_str(&message.payload).unwrap()
}

#[test]
fn discovery_uses_opaque_ids_and_one_device() {
    let messages = ha::player_discovery(&kid());
    assert_eq!(messages.len(), 8);
    let today = config(&messages, "homeassistant/sensor/gamekid_admin_p_0a1b2c3d_today/config");
    assert_eq!(today["unique_id"], "gamekid_admin_p_0a1b2c3d_today");
    assert_eq!(today["name"], "Kid played today");
    assert_eq!(today["state_topic"], "gamekid-admin/player/p_0a1b2c3d/state");
    assert_eq!(today["device"]["identifiers"][0], "gamekid_admin");
    assert_eq!(today["device"]["name"], "GameKid");
    assert_eq!(today["availability_topic"], "gamekid-admin/status");
    let back_at = config(&messages, "homeassistant/sensor/gamekid_admin_p_0a1b2c3d_back_at/config");
    assert_eq!(back_at["device_class"], "timestamp");
    let playing = config(&messages, "homeassistant/binary_sensor/gamekid_admin_p_0a1b2c3d_playing/config");
    assert_eq!(playing["payload_on"], "ON");
    let reset = config(&messages, "homeassistant/button/gamekid_admin_p_0a1b2c3d_reset/config");
    assert_eq!(reset["command_topic"], "gamekid-admin/player/p_0a1b2c3d/reset");
    assert_eq!(reset["retain"], false);
    let wait = config(&messages, "homeassistant/number/gamekid_admin_p_0a1b2c3d_wait_min/config");
    assert_eq!(wait["command_topic"], "gamekid-admin/player/p_0a1b2c3d/wait_min/set");
    assert_eq!(wait["retain"], false, "cap commands are not retained");
    assert_eq!(wait["state_topic"], "gamekid-admin/player/p_0a1b2c3d/caps");
    assert_eq!(wait["value_template"], "{{ value_json.wait_min }}");
    assert_eq!((wait["min"].as_u64(), wait["max"].as_u64()), (Some(1), Some(1440)));
    // Topics and unique ids carry the opaque id, never the name.
    assert!(messages.iter().all(|message| !message.topic.contains("Kid")));
}

#[test]
fn an_unlimited_player_has_no_cap_numbers() {
    let parent = Player { caps: None, ..kid() };
    let messages = ha::player_discovery(&parent);
    for cap in ["session_min", "daily_min", "wait_min"] {
        let topic = format!("homeassistant/number/gamekid_admin_p_0a1b2c3d_{cap}/config");
        let message = messages.iter().find(|message| message.topic == topic).unwrap();
        assert_eq!((message.payload.as_str(), message.retain), ("", true), "cleared");
    }
}

#[test]
fn state_messages() {
    let standing = Standing {
        today_s: 45.0 * MINUTE,
        session_s: 30.0 * MINUTE,
        availability: Availability::Waiting,
        left_s: Some(0.0),
        session_left_s: Some(0.0),
        day_left_s: Some(15.0 * MINUTE),
        back_at: Some(1_799_700_600.0),
    };
    let messages = ha::player_state(&kid(), &standing, true);
    let state = config(&messages, "gamekid-admin/player/p_0a1b2c3d/state");
    assert_eq!(state["today_min"], 45.0);
    assert_eq!(state["availability"], "waiting");
    assert_eq!(state["back_at"], "2027-01-11T20:50:00Z");
    assert_eq!(state["playing"], "ON");
    let caps = config(&messages, "gamekid-admin/player/p_0a1b2c3d/caps");
    assert_eq!(caps, serde_json::json!({"session_min": 30, "daily_min": 60, "wait_min": 20}));
    let free = Standing { availability: Availability::Free, back_at: None, ..standing };
    let state = config(&ha::player_state(&kid(), &free, false), "gamekid-admin/player/p_0a1b2c3d/state");
    assert_eq!(state["back_at"], "None", "Home Assistant's unknown");
    assert_eq!(state["playing"], "OFF");
}

#[test]
fn commands() {
    let kid = PlayerId("p_0a1b2c3d".to_owned());
    assert_eq!(
        ha::parse_command("gamekid-admin/player/p_0a1b2c3d/session_min/set", b"45.0", false),
        Some(Command::SetCap { player: kid.clone(), cap: CapKind::Session, minutes: 45 }),
    );
    assert_eq!(ha::parse_command("gamekid-admin/player/p_0a1b2c3d/session_min/set", b"45", true), None, "retained: stale");
    assert_eq!(ha::parse_command("gamekid-admin/player/p_0a1b2c3d/daily_min/set", b"0", false), None);
    assert_eq!(ha::parse_command("gamekid-admin/player/p_0a1b2c3d/daily_min/set", b"1441", false), None);
    assert_eq!(ha::parse_command("gamekid-admin/player/p_0a1b2c3d/bogus/set", b"10", false), None);
    assert_eq!(ha::parse_command("gamekid-admin/player/p_0a1b2c3d/reset", b"PRESS", false), Some(Command::ResetDay { player: kid }));
    assert_eq!(ha::parse_command("homeassistant/status", b"online", true), Some(Command::HomeAssistantOnline));
    assert_eq!(ha::parse_command("homeassistant/status", b"offline", false), None);
}

#[tokio::test]
async fn commands_become_edits_and_states_follow() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    harness.app.handle_command(&Command::SetCap { player: family.kid.clone(), cap: CapKind::Daily, minutes: 90 });
    let configuration = harness.app.store().configuration().unwrap();
    assert_eq!(configuration.player(&family.kid).unwrap().caps.unwrap().daily_min, 90);
    let published = harness.broker.take();
    let caps_topic = format!("gamekid-admin/player/{}/caps", family.kid);
    let caps = published.iter().rev().find(|message| message.topic == caps_topic).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&caps.payload).unwrap()["daily_min"], 90);

    harness.set_now(MONDAY_15H + MINUTE);
    harness.app.handle_command(&Command::ResetDay { player: family.kid.clone() });
    let configuration = harness.app.store().configuration().unwrap();
    assert_eq!(configuration.player(&family.kid).unwrap().reset_at, Some(MONDAY_15H + MINUTE));

    // A cap on an unlimited player is refused; the state is published again to undo HA's slider.
    harness.broker.take();
    harness.app.handle_command(&Command::SetCap { player: family.parent.clone(), cap: CapKind::Daily, minutes: 5 });
    assert_eq!(harness.app.store().configuration().unwrap().player(&family.parent).unwrap().caps, None);
    assert_ne!(harness.broker.take(), vec![]);
}

#[tokio::test]
async fn removing_a_player_removes_their_entities() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    harness.add_console("gk2000");
    harness.app.announce();
    let announced = harness.broker.take();
    assert!(announced.iter().any(|message| message.topic.contains(&format!("gamekid_admin_{}_today", family.kid))));
    assert!(announced.iter().any(|message| message.topic.ends_with("_last_seen/config")));

    harness.app.remove_player(&family.kid).unwrap();
    let removed = harness.broker.take();
    for topic in [
        format!("homeassistant/sensor/gamekid_admin_{}_today/config", family.kid),
        format!("homeassistant/number/gamekid_admin_{}_session_min/config", family.kid),
        format!("homeassistant/button/gamekid_admin_{}_reset/config", family.kid),
        format!("gamekid-admin/player/{}/state", family.kid),
    ] {
        let message = removed.iter().find(|message| message.topic == topic).unwrap_or_else(|| panic!("{topic}"));
        assert_eq!((message.payload.as_str(), message.retain), ("", true));
    }
    // A later announcement (e.g. Home Assistant restarted) clears them again, never re-creates them.
    harness.app.announce();
    let again = harness.broker.take();
    let today = format!("homeassistant/sensor/gamekid_admin_{}_today/config", family.kid);
    assert!(again.iter().filter(|message| message.topic == today).all(|message| message.payload.is_empty()));
}
