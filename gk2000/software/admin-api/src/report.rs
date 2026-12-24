//! A weekly report's content: per player, total play, per-game totals and the sessions of each
//! day; per console, whether the service had heard from it by the end of the week. The service
//! stores it as JSON and serves it as is.

use gamekid_core::{GameKind, PlayerId};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::DeviceId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub players: Vec<PlayerReport>,
    pub consoles: Vec<ConsoleNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerReport {
    pub player_id: PlayerId,
    pub name: String,
    pub total_s: f64,
    /// Most played first.
    pub games: Vec<GameTotal>,
    /// Days with play, in order.
    pub days: Vec<DayReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameTotal {
    pub kind: GameKind,
    pub name: String,
    pub played_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayReport {
    /// Play day.
    pub day: Date,
    pub played_s: f64,
    pub sessions: Vec<SessionReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionReport {
    pub start: f64,
    pub end: f64,
    pub played_s: f64,
    /// Game names, in order of play.
    pub games: Vec<String>,
}

/// How much of a console's play the report has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "coverage", rename_all = "snake_case")]
pub enum Coverage {
    /// Heard from after the end of the week.
    Complete,
    /// Last heard from before the end of the week: its play since is missing.
    MissingSince {
        last_seen: f64,
    },
    NeverSeen,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleNote {
    pub device_id: DeviceId,
    pub name: String,
    #[serde(flatten)]
    pub coverage: Coverage,
}
