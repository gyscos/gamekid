//! The GameKid's shared rules: the console <-> service protocol types, the configuration
//! document's validity rules, and the play-time rules. Pure code: no I/O, no async runtime.
//! The console (`gamekid-timekeeper`) and the service (`gamekid-admin`) both use it, so they agree.
//!
//! # API
//!
//! - [`protocol`]: the JSON documents of `admin/PROTOCOL.md`, with serde. Reading ignores
//!   unknown fields. [`Document`] is the configuration (`GET /api/device/config`);
//!   [`SegmentsRequest`] / [`SegmentsResponse`] are `POST /api/device/segments`. A console
//!   [`Segment`] and a [`RemoteSegment`] (in [`Document::remote_play`]) share the [`Play`] fields.
//! - [`Document::problems`]: the validity rules; an empty list means valid.
//! - [`games_conf`]: the games that a console shows before its first configuration.
//! - [`PlayDays`]: play days (start at `day_start` in the document's timezone, DST-aware).
//! - [`standing`]: where one player stands at a moment ([`Standing`]: played today, session
//!   played, [`Availability`], play left, back at) from all known plays; [`standings`] does it for
//!   every player of a document plus a console's own plays. `session_left_s` and `day_left_s`
//!   give the session's and the day's play left separately (`left_s` is the smaller). [`sessions`] groups plays into
//!   sessions (for reports). The rules are in the [`usage`] module docs.
//!
//! Times are epoch seconds (`f64`, UTC); caps are minutes, durations seconds.
//!
//! The shared test cases in `core/usage-cases.json` (format in its `format` field) pin the rules;
//! this crate's tests run them all.
//!
//! # Stability
//!
//! Structs that may grow (e.g. [`Player`] with per-day bonus grants: `"bonuses": [{"day":
//! "2026-12-24", "minutes": 30}]`, added to that day's daily cap) derive `Default`: build them
//! with `..Default::default()` so added fields don't break callers.

pub mod days;
pub mod games_conf;
pub mod protocol;
pub mod usage;
mod validate;

use std::fmt;

pub use days::PlayDays;
pub use protocol::{
    Access, Audience, CapKind, Caps, CartridgeUid, Catalog, CatalogGame, DayStart, Document, Game, GameAccess, GameKey,
    GameKind, Handover, MAX_CAP_MIN, Play, Player, PlayerId, RemoteSegment, Segment, SegmentsRequest, SegmentsResponse, Status, UnknownCartridge,
};
pub use usage::{Availability, Session, Standing, UNLIMITED_SESSION_BREAK_S, sessions, standing, standings};
pub use validate::Problem;

/// How long the service keeps other consoles' segments in [`Document::remote_play`] after they end.
pub const REMOTE_PLAY_WINDOW_S: f64 = 48.0 * 3600.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnknownTimezone { name: String, reason: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTimezone { name, reason } => write!(f, "unknown timezone {name:?}: {reason}"),
        }
    }
}

impl std::error::Error for Error {}
