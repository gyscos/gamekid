//! Play-time rules: where a player stands at a moment, from their play.
//!
//! - Time counts only while a game runs: each [`Play`]'s `played_s`, spread evenly over
//!   `start..end` when a play has to be split (at `reset_at` or at a day start).
//! - A session is continuous play: plays separated by breaks shorter than the player's wait. A break
//!   (from the end of one play to the start of the next) of at least `wait_min` starts a new one.
//!   The day start does not end a session.
//! - When the session's play reaches `session_min`, the player waits `wait_min` from the end of
//!   that session's last play (the moment the console locked for it).
//! - When the play day's play reaches `daily_min`, the player waits for the next day start (and for
//!   the end of their session wait, if that comes later).
//! - `reset_at` forgives play before it: the part of a play before `reset_at` counts for nothing,
//!   not for the day, the session nor the wait; the part after it counts, as a new session.
//! - Unlimited players (`caps: None`) are always free. Their play counts like anyone's; their
//!   sessions end at a break of [`UNLIMITED_SESSION_BREAK_S`].
//!
//! The play of every console counts alike (a console's own segments and the document's
//! `remote_play`); plays may overlap and come in any order.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::days::PlayDays;
use crate::protocol::{Caps, Document, Play, Player, PlayerId};
use crate::Error;

/// The break that ends an unlimited player's session (they have no wait).
pub const UNLIMITED_SESSION_BREAK_S: f64 = 20.0 * 60.0;

/// Whether a player may play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    /// May play now.
    Free,
    /// The session reached its cap: waiting for the break to end.
    Waiting,
    /// The day's play reached its cap: waiting for the next play day.
    DayOver,
}

/// Where a player stands at a moment, as if they started or went on playing then.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    /// Counted play in the current play day.
    pub today_s: f64,
    /// Counted play in the current session; 0 once a break of `wait` (unlimited players:
    /// [`UNLIMITED_SESSION_BREAK_S`]) has passed, as a new session would start.
    pub session_s: f64,
    pub availability: Availability,
    /// Play left before the next lock; 0 unless free; `None` for unlimited players.
    pub left_s: Option<f64>,
    /// Play left in the session, at most `day_left_s`; 0 once the session cap is reached; `None`
    /// for unlimited players.
    #[serde(default)]
    pub session_left_s: Option<f64>,
    /// Play left in the play day (daily cap minus today's play, at least 0); `None` for unlimited
    /// players.
    #[serde(default)]
    pub day_left_s: Option<f64>,
    /// When a waiting player may play again (epoch seconds); `None` when free.
    pub back_at: Option<f64>,
}

/// A stretch of continuous play (see the module docs), for reports.
#[derive(Debug, Clone, PartialEq)]
pub struct Session<'a> {
    pub start: f64,
    /// Latest end among its plays.
    pub end: f64,
    pub played_s: f64,
    /// By start.
    pub plays: Vec<&'a Play>,
}

/// Play counted over `start..end`: a whole [`Play`] or the part of one after a cut.
#[derive(Debug, Clone, Copy)]
struct Piece {
    start: f64,
    end: f64,
    played_s: f64,
}

impl Piece {
    fn of(play: &Play) -> Self {
        Self { start: play.start, end: play.end.max(play.start), played_s: play.played_s.max(0.0) }
    }

    /// The part of this piece after `at`, if any (play spread evenly over the piece).
    fn after(self, at: f64) -> Option<Self> {
        if self.start >= at {
            return Some(self);
        }
        if self.end <= at {
            return None;
        }
        let share = (self.end - at) / (self.end - self.start);
        Some(Self { start: at, end: self.end, played_s: self.played_s * share })
    }

    /// The play of this piece within `from..until`.
    fn played_within(self, from: f64, until: f64) -> f64 {
        if self.end <= self.start {
            return if (from..until).contains(&self.start) { self.played_s } else { 0.0 };
        }
        let overlap = self.end.min(until) - self.start.max(from);
        if overlap <= 0.0 {
            return 0.0;
        }
        self.played_s * overlap / (self.end - self.start)
    }
}

/// Totals of one group of pieces.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: f64,
    end: f64,
    played_s: f64,
}

/// Groups pieces sorted by start into sessions; calls `on_piece(session index, piece index)`.
fn group(pieces: &[Piece], break_s: f64, mut on_piece: impl FnMut(usize, usize)) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        match spans.last_mut() {
            Some(span) if piece.start - span.end < break_s => {
                span.end = span.end.max(piece.end);
                span.played_s += piece.played_s;
            }
            _ => spans.push(Span { start: piece.start, end: piece.end, played_s: piece.played_s }),
        }
        on_piece(spans.len() - 1, index);
    }
    spans
}

/// The daily cap of `player` on play day `day`, in seconds. (Per-day bonus grants go here.)
fn daily_cap_s(caps: Caps, _day: Date) -> f64 {
    f64::from(caps.daily_min) * 60.0
}

/// Where `player` stands at `now`. `plays`: every known play, of any player and console, in any
/// order; only `player`'s count.
pub fn standing(player: &Player, plays: &[&Play], days: &PlayDays, now: f64) -> Standing {
    let reset_at = player.reset_at.unwrap_or(f64::NEG_INFINITY);
    let mut pieces: Vec<Piece> = plays
        .iter()
        .filter(|play| play.player_id == player.id)
        .filter_map(|play| Piece::of(play).after(reset_at))
        .collect();
    pieces.sort_by(|a, b| a.start.total_cmp(&b.start));

    let today = days.day_of(now);
    let today_start = days.start_of(today);
    let next_day_start = days.next_start(now);
    let today_s = pieces.iter().map(|piece| piece.played_within(today_start, next_day_start)).sum();

    let break_s = player.caps.map_or(UNLIMITED_SESSION_BREAK_S, |caps| f64::from(caps.wait_min) * 60.0);
    let session = group(&pieces, break_s, |_, _| {})
        .last()
        .copied()
        .filter(|session| now - session.end < break_s);
    let session_s = session.map_or(0.0, |session| session.played_s);
    let Some(caps) = player.caps else {
        return Standing {
            today_s,
            session_s,
            availability: Availability::Free,
            left_s: None,
            session_left_s: None,
            day_left_s: None,
            back_at: None,
        };
    };
    let session_cap_s = f64::from(caps.session_min) * 60.0;
    let session_back_at = session.filter(|_| session_s >= session_cap_s).map(|session| session.end + break_s);

    let day_left_s = (daily_cap_s(caps, today) - today_s).max(0.0);
    let session_left_s = (session_cap_s - session_s).max(0.0).min(day_left_s);
    if day_left_s <= 0.0 {
        let back_at = session_back_at.map_or(next_day_start, |back_at| back_at.max(next_day_start));
        return Standing {
            today_s,
            session_s,
            availability: Availability::DayOver,
            left_s: Some(0.0),
            session_left_s: Some(session_left_s),
            day_left_s: Some(day_left_s),
            back_at: Some(back_at),
        };
    }
    if let Some(back_at) = session_back_at {
        return Standing {
            today_s,
            session_s,
            availability: Availability::Waiting,
            left_s: Some(0.0),
            session_left_s: Some(session_left_s),
            day_left_s: Some(day_left_s),
            back_at: Some(back_at),
        };
    }
    Standing {
        today_s,
        session_s,
        availability: Availability::Free,
        left_s: Some(session_left_s),
        session_left_s: Some(session_left_s),
        day_left_s: Some(day_left_s),
        back_at: None,
    }
}

/// Every player's standing at `now` from the document (its `remote_play` included) and the
/// console's own plays `local`.
pub fn standings(document: &Document, local: &[Play], now: f64) -> Result<BTreeMap<PlayerId, Standing>, Error> {
    let days = PlayDays::new(document.day_start, &document.timezone)?;
    let plays: Vec<&Play> = local.iter().chain(document.remote_play.iter().map(|remote| &remote.play)).collect();
    Ok(document
        .players
        .iter()
        .map(|player| (player.id.clone(), standing(player, &plays, &days, now)))
        .collect())
}

/// Groups `plays` (one player's, any order; `reset_at` is not applied) into sessions separated by
/// breaks of at least `break_s`, in order.
pub fn sessions<'a>(plays: &[&'a Play], break_s: f64) -> Vec<Session<'a>> {
    let mut sorted = plays.to_vec();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let pieces: Vec<Piece> = sorted.iter().map(|play| Piece::of(play)).collect();
    let mut members: Vec<Vec<&'a Play>> = Vec::new();
    let spans = group(&pieces, break_s, |session, piece| {
        if members.len() <= session {
            members.push(Vec::new());
        }
        members[session].push(sorted[piece]);
    });
    spans
        .into_iter()
        .zip(members)
        .map(|(span, plays)| Session { start: span.start, end: span.end, played_s: span.played_s, plays })
        .collect()
}
