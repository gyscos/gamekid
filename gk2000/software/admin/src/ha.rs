//! Home Assistant over MQTT: discovery of one "GameKid" device with, per player, sensors (played
//! today, standing, back at), a "playing" binary sensor, cap numbers and a reset-day button, and per
//! console a "last seen" sensor. Entity unique ids use the opaque player and console ids.
//!
//! The functions here only build messages; [`crate::mqtt`] sends them and feeds commands back.
//!
//! Topics (`<p>`: player id, `<d>`: console id):
//! - `gamekid-admin/status`: `online` / `offline` (retained, last will)
//! - `gamekid-admin/player/<p>/state`: JSON, see [`player_state`] (retained)
//! - `gamekid-admin/player/<p>/caps`: JSON `{"session_min", "daily_min", "wait_min"}` (retained)
//! - `gamekid-admin/player/<p>/<cap>/set`: command, minutes (`<cap>`: `session_min`, ...), not retained
//! - `gamekid-admin/player/<p>/reset`: command `PRESS`, not retained
//! - `gamekid-admin/console/<d>/state`: JSON `{"last_seen", "skew_s"}` (retained)
//! - `gamekid-admin/report`: weekly report notification, see [`crate::delivery`] (not retained)

use gamekid_core::{CapKind, MAX_CAP_MIN, Player, PlayerId, Standing};
use serde_json::{Value, json};

use crate::format;
use crate::store::DeviceRow;

pub const BASE: &str = "gamekid-admin";
pub const STATUS_TOPIC: &str = "gamekid-admin/status";
const DISCOVERY_PREFIX: &str = "homeassistant";
/// Home Assistant publishes `online` here when it starts.
pub const HA_STATUS_TOPIC: &str = "homeassistant/status";
/// Topics that the service subscribes to.
pub const SUBSCRIPTIONS: [&str; 3] = ["gamekid-admin/player/+/+/set", "gamekid-admin/player/+/reset", HA_STATUS_TOPIC];

/// One MQTT message to publish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub topic: String,
    /// Empty with `retain` clears a retained message (and removes a discovered entity).
    pub payload: String,
    pub retain: bool,
}

impl Message {
    fn retained(topic: String, payload: String) -> Self {
        Self { topic, payload, retain: true }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("MQTT publish failed: {0}")]
pub struct PublishError(pub String);

/// Sends messages to the broker (queued; delivered once connected).
pub trait Publish: Send + Sync {
    fn publish(&self, message: Message) -> Result<(), PublishError>;
}

/// What Home Assistant asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    SetCap { player: PlayerId, cap: CapKind, minutes: u32 },
    ResetDay { player: PlayerId },
    /// Home Assistant (re)started: announce everything again.
    HomeAssistantOnline,
}

fn device() -> Value {
    json!({"identifiers": ["gamekid_admin"], "name": "GameKid", "manufacturer": "GameKid", "model": "gamekid-admin"})
}

fn player_topic(id: &PlayerId) -> String {
    format!("{BASE}/player/{id}")
}

/// Every discovery config topic that a player can have.
fn player_config_topics(id: &PlayerId) -> Vec<String> {
    let mut topics: Vec<String> = ["sensor/{}_today", "sensor/{}_standing", "sensor/{}_back_at", "binary_sensor/{}_playing", "button/{}_reset"]
        .iter()
        .map(|pattern| pattern.replace("{}", &unique_id(id)))
        .collect();
    topics.extend(CapKind::ALL.map(|cap| format!("number/{}_{}", unique_id(id), cap.field())));
    topics.into_iter().map(|topic| format!("{DISCOVERY_PREFIX}/{topic}/config")).collect()
}

fn unique_id(id: &PlayerId) -> String {
    format!("gamekid_admin_{id}")
}

fn config(component: &str, object: &str, mut payload: Value) -> Message {
    payload["unique_id"] = json!(object);
    payload["device"] = device();
    payload["availability_topic"] = json!(STATUS_TOPIC);
    Message::retained(format!("{DISCOVERY_PREFIX}/{component}/{object}/config"), payload.to_string())
}

fn cap_name(cap: CapKind) -> &'static str {
    match cap {
        CapKind::Session => "session limit",
        CapKind::Daily => "daily limit",
        CapKind::Wait => "wait between sessions",
    }
}

/// Discovery configs of a player's entities (cap numbers only for a capped player; an unlimited
/// player's are cleared).
pub fn player_discovery(player: &Player) -> Vec<Message> {
    let id = unique_id(&player.id);
    let topic = player_topic(&player.id);
    let state = format!("{topic}/state");
    let name = &player.name;
    let mut messages = vec![
        config("sensor", &format!("{id}_today"), json!({
            "name": format!("{name} played today"), "state_topic": state, "value_template": "{{ value_json.today_min }}",
            "unit_of_measurement": "min", "icon": "mdi:gamepad-variant",
        })),
        config("sensor", &format!("{id}_standing"), json!({
            "name": format!("{name} standing"), "state_topic": state, "value_template": "{{ value_json.availability }}",
            "device_class": "enum", "options": ["free", "waiting", "day_over"], "icon": "mdi:timer-sand",
        })),
        config("sensor", &format!("{id}_back_at"), json!({
            "name": format!("{name} back at"), "state_topic": state, "value_template": "{{ value_json.back_at }}",
            "device_class": "timestamp",
        })),
        config("binary_sensor", &format!("{id}_playing"), json!({
            "name": format!("{name} playing"), "state_topic": state, "value_template": "{{ value_json.playing }}",
            "payload_on": "ON", "payload_off": "OFF", "icon": "mdi:controller",
        })),
        config("button", &format!("{id}_reset"), json!({
            "name": format!("{name} reset day"), "command_topic": format!("{topic}/reset"), "payload_press": "PRESS",
            "retain": false, "icon": "mdi:restore",
        })),
    ];
    for cap in CapKind::ALL {
        let object = format!("{id}_{}", cap.field());
        if player.caps.is_none() {
            messages.push(Message::retained(format!("{DISCOVERY_PREFIX}/number/{object}/config"), String::new()));
            continue;
        }
        messages.push(config("number", &object, json!({
            "name": format!("{name} {}", cap_name(cap)),
            "state_topic": format!("{topic}/caps"), "value_template": format!("{{{{ value_json.{} }}}}", cap.field()),
            "command_topic": format!("{topic}/{}/set", cap.field()), "retain": false,
            "min": 1, "max": MAX_CAP_MIN, "step": 1, "mode": "box", "unit_of_measurement": "min",
            "icon": "mdi:timer-cog-outline",
        })));
    }
    messages
}

/// Clears a removed player's entities and retained state.
pub fn player_removal(id: &PlayerId) -> Vec<Message> {
    let topic = player_topic(id);
    player_config_topics(id)
        .into_iter()
        .chain([format!("{topic}/state"), format!("{topic}/caps")])
        .map(|topic| Message::retained(topic, String::new()))
        .collect()
}

/// A player's state and caps. `back_at` is RFC 3339, or `None` (Home Assistant's "unknown").
pub fn player_state(player: &Player, standing: &Standing, is_playing: bool) -> Vec<Message> {
    let topic = player_topic(&player.id);
    let state = json!({
        "today_min": (standing.today_s / 6.0).round() / 10.0,
        "session_min": (standing.session_s / 6.0).round() / 10.0,
        "availability": standing.availability,
        "back_at": standing.back_at.map_or_else(|| "None".to_owned(), format::rfc3339),
        "playing": if is_playing { "ON" } else { "OFF" },
    });
    let mut messages = vec![Message::retained(format!("{topic}/state"), state.to_string())];
    if let Some(caps) = player.caps {
        messages.push(Message::retained(format!("{topic}/caps"), serde_json::to_string(&caps).expect("caps serialize")));
    }
    messages
}

/// Discovery config of a console's "last seen" sensor.
pub fn device_discovery(device: &DeviceRow) -> Message {
    config("sensor", &format!("gamekid_admin_{}_last_seen", device.id), json!({
        "name": format!("{} last seen", device.name), "state_topic": format!("{BASE}/console/{}/state", device.id),
        "value_template": "{{ value_json.last_seen }}", "json_attributes_topic": format!("{BASE}/console/{}/state", device.id),
        "device_class": "timestamp", "icon": "mdi:access-point-network",
    }))
}

pub fn device_state(device: &DeviceRow) -> Message {
    let state = json!({
        "last_seen": device.last_seen.map_or_else(|| "None".to_owned(), format::rfc3339),
        "skew_s": device.skew_s.map(f64::round),
    });
    Message::retained(format!("{BASE}/console/{}/state", device.id), state.to_string())
}

/// The command that a received message carries, if any. Retained commands are stale and ignored.
pub fn parse_command(topic: &str, payload: &[u8], is_retained: bool) -> Option<Command> {
    let payload = std::str::from_utf8(payload).ok()?.trim();
    if topic == HA_STATUS_TOPIC {
        return (payload == "online").then_some(Command::HomeAssistantOnline);
    }
    if is_retained {
        return None;
    }
    let rest = topic.strip_prefix(BASE)?.strip_prefix("/player/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [player, "reset"] if payload == "PRESS" => Some(Command::ResetDay { player: PlayerId((*player).to_owned()) }),
        [player, field, "set"] => {
            let cap = CapKind::ALL.into_iter().find(|cap| cap.field() == *field)?;
            let minutes: f64 = payload.parse().ok()?;
            if !(1.0..=f64::from(MAX_CAP_MIN)).contains(&minutes) {
                return None;
            }
            Some(Command::SetCap { player: PlayerId((*player).to_owned()), cap, minutes: minutes.round() as u32 })
        }
        _ => None,
    }
}
