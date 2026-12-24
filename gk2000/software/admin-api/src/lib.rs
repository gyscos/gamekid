//! The parents' JSON API of `gamekid-admin` (`/api/admin/...`, see `admin/ADMIN_API.md`): the
//! request and response types, shared by the service and its clients, and the display rules
//! ([`format`]) that every front end uses, so the web page and the terminal UI say the same
//! things.
//!
//! Times are epoch seconds (`f64`, UTC) on the service's clock; caps are minutes, durations
//! seconds. Player and console ids are opaque.

pub mod format;
pub mod report;

use gamekid_core::{
    Access, Caps, CartridgeUid, DayStart, Game, GameKey, Play, Player, PlayerId, Standing, Status,
};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// Days of play that the history shows by default.
pub const HISTORY_DAYS: u32 = 7;
/// Longest history window, in days.
pub const MAX_HISTORY_DAYS: u32 = 92;
/// A console clock further off than this is flagged.
pub const SKEW_WARNING_S: f64 = 30.0;

/// A console's opaque id (`d_1a2b3c4d`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeviceId(pub String);

impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A typed cartridge UID, normalized: lower case, without separators (`04:A1:B2` -> `04a1b2`).
/// The API takes normalized UIDs only: front ends normalize what the parents type.
pub fn normalize_uid(text: &str) -> CartridgeUid {
    CartridgeUid(
        text.chars()
            .filter(|c| !matches!(c, ':' | ' ' | '-'))
            .collect::<String>()
            .to_lowercase(),
    )
}

/// Body of `POST /api/admin/login`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    pub password: String,
}

/// A parent's login session: `token` goes in `Authorization: Bearer <token>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub expires_at: f64,
}

/// The settings that the parents edit (part of the configuration document).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySettings {
    pub day_start: DayStart,
    /// Minutes without input before a console locks, from 1 to [`gamekid_core::MAX_CAP_MIN`].
    pub idle_lock_min: u32,
    /// IANA name.
    pub timezone: String,
}

/// `GET /api/admin/settings`: the editable settings and those of the service's environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(flatten)]
    pub play: PlaySettings,
    /// When weekly reports are made: weekday and local time (`sun 20:00`).
    pub report_at: String,
    /// Whether reports are announced over MQTT (Home Assistant).
    pub is_mqtt_enabled: bool,
}

/// What the parents edit about a player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerFields {
    /// Not empty.
    pub name: String,
    /// RGB.
    pub colour: [u8; 3],
    /// `None`: unlimited. Each cap is from 1 to [`gamekid_core::MAX_CAP_MIN`] minutes.
    pub caps: Option<Caps>,
}

/// Where a new player's first cartridge comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "uid", rename_all = "snake_case")]
pub enum FirstCartridge {
    /// None for now.
    Later,
    /// The next unknown cartridge that a console reads (the player waits for it).
    Next,
    /// This UID (normalized, see [`normalize_uid`]).
    Uid(CartridgeUid),
}

/// Body of `POST /api/admin/players`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewPlayer {
    #[serde(flatten)]
    pub fields: PlayerFields,
    pub cartridge: FirstCartridge,
}

/// Answer of `POST /api/admin/players`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedPlayer {
    pub id: PlayerId,
}

/// A player with where they stand now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    #[serde(flatten)]
    pub player: Player,
    pub standing: Standing,
    /// Name of the console that is unlocked for them.
    pub playing_on: Option<String>,
}

/// How likely something is to work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Likelihood {
    No,
    /// Unsure, or with a real limitation.
    Maybe,
    Yes,
}

impl Likelihood {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Maybe => "maybe",
            Self::Yes => "yes",
        }
    }

    pub fn from_name(text: &str) -> Option<Self> {
        [Self::No, Self::Maybe, Self::Yes]
            .into_iter()
            .find(|likelihood| likelihood.as_str() == text)
    }
}

/// A rough guess of how well a game suits the consoles. Nobody tested it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rating {
    /// Playable to the end with the GameKid's own controls: one analog stick, no mouse, no keyboard.
    pub controls: Likelihood,
    /// Playable to the end with an Xbox controller.
    pub xbox: Likelihood,
    /// Fast enough on an Intel N100, on Linux.
    pub n100: Likelihood,
    /// Why not, in a few words; empty if there is nothing to say.
    pub note: String,
}

/// A game that a console has or can install, or an enabled game that no console has any more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    #[serde(flatten)]
    pub game: Game,
    /// What it runs on, for display (`SNES`, `Steam`).
    pub system: String,
    /// The consoles that list it.
    pub installs: Vec<GameInstall>,
    /// `None`: off.
    pub access: Option<Access>,
    /// `None`: nobody rated it.
    #[serde(default)]
    pub rating: Option<Rating>,
}

/// A game on one console.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameInstall {
    /// Its name.
    pub console: String,
    pub is_installed: bool,
}

/// `GET /api/admin/games`, by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameList {
    pub games: Vec<GameState>,
}

/// A change of one game's access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEdit {
    #[serde(flatten)]
    pub key: GameKey,
    /// `None`: switches the game off.
    pub access: Option<Access>,
}

/// Body of `PUT /api/admin/games`: all the edits are made, or none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEdits {
    pub games: Vec<GameEdit>,
}

/// A console as the service knows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Console {
    pub id: DeviceId,
    pub name: String,
    pub created_at: f64,
    /// Last request from it.
    pub last_seen: Option<f64>,
    /// Console clock minus service clock.
    pub skew_s: Option<f64>,
    /// Its latest status, and when it came.
    pub status: Option<Status>,
    pub status_at: Option<f64>,
    /// False once its token is revoked: it can no longer connect.
    pub has_token: bool,
}

/// An unknown cartridge that a console read and that belongs to nobody.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeenCartridge {
    pub uid: CartridgeUid,
    pub device_id: DeviceId,
    /// Name of the console.
    pub console: String,
    /// When the console read it.
    pub seen_at: f64,
}

/// The latest wait for the next unknown cartridge that a console reads (one at a time).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WaitState {
    /// The next unknown cartridge that a console reads before `until` goes to the player.
    Waiting {
        player_id: PlayerId,
        since: f64,
        until: f64,
    },
    /// A console read one: it is now the player's.
    Done {
        player_id: PlayerId,
        uid: CartridgeUid,
    },
    /// No new cartridge was read before `until`.
    Expired { player_id: PlayerId, until: f64 },
}

impl WaitState {
    pub fn player_id(&self) -> &PlayerId {
        match self {
            Self::Waiting { player_id, .. }
            | Self::Done { player_id, .. }
            | Self::Expired { player_id, .. } => player_id,
        }
    }
}

/// `GET /api/admin/dashboard`: what the service knows now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dashboard {
    /// The service's clock.
    pub now: f64,
    pub day_start: DayStart,
    /// IANA name, for local times.
    pub timezone: String,
    /// Oldest first.
    pub players: Vec<PlayerState>,
    /// By name.
    pub consoles: Vec<Console>,
    /// Latest first.
    pub unknown_cartridges: Vec<SeenCartridge>,
    /// The latest wait, over or not.
    pub wait: Option<WaitState>,
    /// Why consoles refuse the configuration (empty when it is valid).
    pub problems: Vec<String>,
}

impl Dashboard {
    pub fn player(&self, id: &PlayerId) -> Option<&PlayerState> {
        self.players.iter().find(|state| &state.player.id == id)
    }
}

/// Body of `POST /api/admin/cartridges`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    /// Normalized (see [`normalize_uid`]).
    pub uid: CartridgeUid,
    pub player_id: PlayerId,
}

/// A console's play upload in one epoch (a console database's lifetime).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Epoch {
    pub device_id: DeviceId,
    pub epoch: String,
    /// Every segment up to this seq is stored.
    pub acked_seq: u64,
    /// Highest seq received: above `acked_seq`, segments are missing.
    pub highest_seq: u64,
}

/// `GET /api/admin/consoles`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleList {
    /// By name.
    pub consoles: Vec<Console>,
    pub epochs: Vec<Epoch>,
}

/// Body of `POST /api/admin/consoles`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewConsole {
    pub name: String,
}

/// A console's new token, which the service shows only once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleToken {
    pub device_id: DeviceId,
    pub token: String,
    /// The URL that the console must use.
    pub service_url: String,
}

/// One play of the history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryPlay {
    #[serde(flatten)]
    pub play: Play,
    /// Name of the player (removed players keep theirs).
    pub player: String,
    pub device_id: DeviceId,
    /// Name of the console.
    pub console: String,
}

/// The play that started in one play day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryDay {
    pub day: Date,
    pub played_s: f64,
    /// Latest first.
    pub plays: Vec<HistoryPlay>,
}

/// `GET /api/admin/history`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Latest first; days without play are left out.
    pub days: Vec<HistoryDay>,
}

/// A weekly report without its content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportSummary {
    pub id: i64,
    /// The week: play that started in `window_start..window_end`.
    pub window_start: f64,
    pub window_end: f64,
    pub generated_at: f64,
    /// When late play last changed it.
    pub amended_at: Option<f64>,
    /// When its notification went out.
    pub delivered_at: Option<f64>,
}

/// `GET /api/admin/reports`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportList {
    /// Latest first.
    pub reports: Vec<ReportSummary>,
}

/// `GET /api/admin/reports/{id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FullReport {
    #[serde(flatten)]
    pub summary: ReportSummary,
    pub body: report::Body,
}

/// The body of every error answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// For the parents.
    pub error: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uids_are_normalized() {
        assert_eq!(
            normalize_uid("04:A1 b2-C3"),
            CartridgeUid("04a1b2c3".to_owned())
        );
    }

    #[test]
    fn first_cartridge_json() {
        let uid = FirstCartridge::Uid(CartridgeUid("04a1".to_owned()));
        assert_eq!(
            serde_json::to_value(&uid).unwrap(),
            serde_json::json!({"kind": "uid", "uid": "04a1"})
        );
        let next: FirstCartridge = serde_json::from_str(r#"{"kind": "next"}"#).unwrap();
        assert_eq!(next, FirstCartridge::Next);
    }

    #[test]
    fn wait_state_json() {
        let wait = WaitState::Done {
            player_id: PlayerId("p_1".to_owned()),
            uid: CartridgeUid("b1b1".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(&wait).unwrap(),
            serde_json::json!({"state": "done", "player_id": "p_1", "uid": "b1b1"})
        );
    }
}
