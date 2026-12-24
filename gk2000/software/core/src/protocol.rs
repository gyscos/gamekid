//! The JSON documents exchanged between a console and the service (see `admin/PROTOCOL.md`).
//!
//! Every type ignores unknown fields when it is read, so either side can add fields first.
//! Times are epoch seconds (UTC) as `f64`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Longest cap, in minutes (a day).
pub const MAX_CAP_MIN: u32 = 24 * 60;

/// A player's opaque, stable id (`p_3f9c2a71`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(pub String);

impl PlayerId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An NFC tag's factory UID, lower-case hex (`04a1b2c3`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CartridgeUid(pub String);

impl CartridgeUid {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this is non-empty lower-case hex with an even number of digits.
    pub fn is_well_formed(&self) -> bool {
        !self.0.is_empty()
            && self.0.len().is_multiple_of(2)
            && self.0.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }
}

impl fmt::Display for CartridgeUid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Moment of the day (local, in the document's timezone) at which a play day starts. JSON `"HH:MM"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DayStart {
    hour: u8,
    minute: u8,
}

impl DayStart {
    /// `None` unless `hour` < 24 and `minute` < 60.
    pub fn new(hour: u8, minute: u8) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self { hour, minute })
    }

    pub fn hour(self) -> u8 {
        self.hour
    }

    pub fn minute(self) -> u8 {
        self.minute
    }
}

impl Default for DayStart {
    /// 04:00.
    fn default() -> Self {
        Self { hour: 4, minute: 0 }
    }
}

impl fmt::Display for DayStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// The text is not `HH:MM` (24-hour clock, two digits each).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadDayStart(pub String);

impl fmt::Display for BadDayStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "day_start {:?} is not HH:MM", self.0)
    }
}

impl std::error::Error for BadDayStart {}

impl FromStr for DayStart {
    type Err = BadDayStart;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || BadDayStart(text.to_owned());
        let (hour, minute) = text.split_once(':').ok_or_else(bad)?;
        let is_two_digits = |part: &str| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit());
        if !is_two_digits(hour) || !is_two_digits(minute) {
            return Err(bad());
        }
        Self::new(hour.parse().map_err(|_| bad())?, minute.parse().map_err(|_| bad())?).ok_or_else(bad)
    }
}

impl Serialize for DayStart {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DayStart {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// A player's limits, in minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Caps {
    /// Longest session: continuous play, where a break of at least `wait_min` starts a new one.
    pub session_min: u32,
    /// Total play per play day.
    pub daily_min: u32,
    /// Wait after a session reaches its cap, and the break that ends a session.
    pub wait_min: u32,
}

/// Which of the three caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CapKind {
    Session,
    Daily,
    Wait,
}

impl CapKind {
    pub const ALL: [Self; 3] = [Self::Session, Self::Daily, Self::Wait];

    /// The field name in [`Caps`] (`session_min`, ...).
    pub fn field(self) -> &'static str {
        match self {
            Self::Session => "session_min",
            Self::Daily => "daily_min",
            Self::Wait => "wait_min",
        }
    }
}

impl Caps {
    pub fn get(&self, kind: CapKind) -> u32 {
        match kind {
            CapKind::Session => self.session_min,
            CapKind::Daily => self.daily_min,
            CapKind::Wait => self.wait_min,
        }
    }

    pub fn set(&mut self, kind: CapKind, minutes: u32) {
        match kind {
            CapKind::Session => self.session_min = minutes,
            CapKind::Daily => self.daily_min = minutes,
            CapKind::Wait => self.wait_min = minutes,
        }
    }
}

/// One player of the configuration document.
///
/// Fields may be added (e.g. per-day bonus grants): build values with `..Default::default()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    /// RGB.
    pub colour: [u8; 3],
    /// `None`: unlimited.
    pub caps: Option<Caps>,
    #[serde(default)]
    pub cartridges: Vec<CartridgeUid>,
    /// Play before this moment doesn't count ("forgive everything played before"). `None`: never reset.
    #[serde(default)]
    pub reset_at: Option<f64>,
}

/// What a game is, for display and per-game totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameKind {
    Retroarch,
    Scummvm,
    Steam,
    /// Also any kind that this version doesn't know.
    #[serde(other)]
    Other,
}

impl GameKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retroarch => "retroarch",
            Self::Scummvm => "scummvm",
            Self::Steam => "steam",
            Self::Other => "other",
        }
    }

    /// The kind named `text`, or [`GameKind::Other`] for an unknown name.
    pub fn from_name(text: &str) -> Self {
        match text {
            "retroarch" => Self::Retroarch,
            "scummvm" => Self::Scummvm,
            "steam" => Self::Steam,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Game {
    pub kind: GameKind,
    /// Stable for the game: ROM path relative to the ROM root, Steam app id, `ScummVM` target.
    pub id: String,
    /// For display.
    pub name: String,
}

/// Which game: what stays the same whatever its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GameKey {
    pub kind: GameKind,
    /// As [`Game::id`].
    pub id: String,
}

impl fmt::Display for GameKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.kind.as_str(), self.id)
    }
}

impl Game {
    pub fn key(&self) -> GameKey {
        GameKey { kind: self.kind, id: self.id.clone() }
    }
}

/// Who sees an enabled game. JSON: `"everyone"`, or a list of player ids.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    /// Future players too.
    Everyone,
    /// Nobody if empty (its players were removed).
    #[serde(untagged)]
    Only(Vec<PlayerId>),
}

impl Audience {
    pub fn includes(&self, player: &PlayerId) -> bool {
        match self {
            Self::Everyone => true,
            Self::Only(players) => players.contains(player),
        }
    }
}

/// What happens to a paused game when another player logs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Handover {
    /// The other player goes on with it, if they see it.
    Continue,
    /// It closes first.
    Close,
}

impl Handover {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Close => "close",
        }
    }
}

/// How an enabled game is shared.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Access {
    pub audience: Audience,
    pub handover: Handover,
}

/// An enabled game, in [`Document::games`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GameAccess {
    #[serde(flatten)]
    pub key: GameKey,
    #[serde(flatten)]
    pub access: Access,
}

/// A game that a console has or can install.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CatalogGame {
    #[serde(flatten)]
    pub game: Game,
    /// What it runs on, for display (`SNES`, `Steam`).
    pub system: String,
    pub is_installed: bool,
}

/// `PUT /api/device/catalog` body: every game that a console has or can install.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Catalog {
    /// Changes with `games`. Opaque to the service, not empty.
    pub hash: String,
    pub games: Vec<CatalogGame>,
}

/// One stretch of play by one player in one game: the part common to a console's [`Segment`] and
/// the document's [`RemoteSegment`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub player_id: PlayerId,
    pub start: f64,
    /// Latest moment of play so far, for an open segment.
    pub end: f64,
    /// Counted play (a game running, stalls excluded): at most `end - start`.
    pub played_s: f64,
    /// Still growing: re-sent with a later `end`.
    pub is_open: bool,
    pub game: Game,
}

/// A segment as a console sends it. Key: `(device, epoch, seq)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub seq: u64,
    #[serde(flatten)]
    pub play: Play,
}

/// Another console's segment, in the document's `remote_play`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteSegment {
    /// Opaque, stable for the segment: a growing open segment keeps its key.
    pub key: String,
    /// The other console's name.
    pub device: String,
    #[serde(flatten)]
    pub play: Play,
}

/// The configuration document (`GET /api/device/config`).
///
/// Fields may be added: build values with `..Default::default()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Document {
    /// Change detector, nothing more.
    pub rev: u64,
    pub day_start: DayStart,
    pub idle_lock_min: u32,
    /// IANA name (`America/New_York`).
    pub timezone: String,
    pub players: Vec<Player>,
    /// Other consoles' play that ended in the last 48 h (as seen by the service).
    #[serde(default)]
    pub remote_play: Vec<RemoteSegment>,
    /// The enabled games; every other game is off. `None`: the service doesn't manage games (older
    /// than this field).
    #[serde(default)]
    pub games: Option<Vec<GameAccess>>,
}

impl Document {
    pub fn player(&self, id: &PlayerId) -> Option<&Player> {
        self.players.iter().find(|player| &player.id == id)
    }
}

/// The last cartridge that a console read and that belongs to no player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnknownCartridge {
    pub uid: CartridgeUid,
    /// Console clock.
    pub seen_at: f64,
}

/// A console's state, sent with its segments.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Status {
    /// The player whom the console is unlocked for, if any.
    #[serde(default)]
    pub playing: Option<PlayerId>,
    /// Console clock when the request was made.
    #[serde(default)]
    pub clock: Option<f64>,
    /// Rev of the document that the console uses.
    #[serde(default)]
    pub config_rev: Option<u64>,
    /// Why the console refused the latest document, if it did.
    #[serde(default)]
    pub config_error: Option<String>,
}

/// `POST /api/device/segments` body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SegmentsRequest {
    /// Random id created with the console's database.
    pub epoch: String,
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub unknown_cartridge: Option<UnknownCartridge>,
    #[serde(default)]
    pub status: Option<Status>,
}

/// `POST /api/device/segments` answer.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SegmentsResponse {
    /// Highest `seq` of this `(device, epoch)` up to which the service holds every segment
    /// (`seq` counts from 1; 0: none).
    pub acked_seq: u64,
    /// The hash of the catalog that the service holds from this console; empty if it holds none.
    /// `None`: the service takes no catalog (older than this field).
    #[serde(default)]
    pub catalog_hash: Option<String>,
}
