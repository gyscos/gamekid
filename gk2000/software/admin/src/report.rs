//! Weekly reports: per player, total play, per-game totals and the sessions of each day; per
//! console, whether the service had heard from it by the end of the week (else its play since is
//! missing). One report per week, ending at the scheduled moment (default Sunday 20:00 local);
//! it is amended when play of that week arrives late.

use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;

use gamekid_core::days::{seconds, timestamp};
use gamekid_core::{GameKind, Play, PlayDays, PlayerId, UNLIMITED_SESSION_BREAK_S, sessions};
use jiff::ToSpan;
use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;

use crate::app::{App, AppError};
use crate::delivery::Notification;
use crate::format;
use crate::store::{CONSOLE_RETENTION_S, DeviceId, Store, StoredReport};

/// A stored report's content (JSON in the database), as the API serves it.
pub use gamekid_admin_api::report::{Body, ConsoleNote, Coverage, DayReport, GameTotal, PlayerReport, SessionReport};

/// A report missed while the service was down is still made if its moment is this recent.
const CATCH_UP_S: f64 = 7.0 * 86400.0;
/// Games listed per player in the notification.
const NOTIFICATION_GAMES: usize = 3;

/// When reports are made: a weekday and a local time (`sun 20:00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    pub weekday: Weekday,
    pub time: Time,
}

impl FromStr for Schedule {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || format!("{text:?} is not a weekday and a time, like \"sun 20:00\"");
        let (day, time) = text.trim().split_once(' ').ok_or_else(bad)?;
        let weekday = match day.to_ascii_lowercase().as_str() {
            "mon" => Weekday::Monday,
            "tue" => Weekday::Tuesday,
            "wed" => Weekday::Wednesday,
            "thu" => Weekday::Thursday,
            "fri" => Weekday::Friday,
            "sat" => Weekday::Saturday,
            "sun" => Weekday::Sunday,
            _ => return Err(bad()),
        };
        let day_start: gamekid_core::DayStart = time.trim().parse().map_err(|_| bad())?;
        let time = Time::new(day_start.hour().cast_signed(), day_start.minute().cast_signed(), 0, 0).map_err(|_| bad())?;
        Ok(Self { weekday, time })
    }
}

impl std::fmt::Display for Schedule {
    /// "sun 20:00".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.weekday_name(), self.time.strftime("%H:%M"))
    }
}

impl Schedule {
    /// "sun".
    pub fn weekday_name(&self) -> &'static str {
        match self.weekday {
            Weekday::Monday => "mon",
            Weekday::Tuesday => "tue",
            Weekday::Wednesday => "wed",
            Weekday::Thursday => "thu",
            Weekday::Friday => "fri",
            Weekday::Saturday => "sat",
            Weekday::Sunday => "sun",
        }
    }

    fn moment_on(&self, date: Date, timezone: &TimeZone) -> f64 {
        seconds(date.to_datetime(self.time).to_zoned_datetime(timezone.clone()).expect("dates in range").timestamp())
    }

    /// The latest scheduled moment at or before `now`.
    pub fn latest(&self, timezone: &TimeZone, now: f64) -> f64 {
        let today = timestamp(now).to_zoned_datetime(timezone.clone()).date();
        let days_back = (today.weekday().to_monday_zero_offset() - self.weekday.to_monday_zero_offset()).rem_euclid(7);
        let date = today.checked_sub(i64::from(days_back).days()).expect("dates in range");
        let moment = self.moment_on(date, timezone);
        if moment <= now {
            return moment;
        }
        self.moment_on(date.checked_sub(7.days()).expect("dates in range"), timezone)
    }

    /// The scheduled moment a week before `moment` (one of this schedule's moments).
    pub fn previous(&self, timezone: &TimeZone, moment: f64) -> f64 {
        let date = timestamp(moment).to_zoned_datetime(timezone.clone()).date();
        self.moment_on(date.checked_sub(7.days()).expect("dates in range"), timezone)
    }
}

/// The report of the play that started in `window_start..window_end`, from what the store holds.
pub fn build(store: &Store, window_start: f64, window_end: f64) -> Result<Body, AppError> {
    let configuration = store.configuration()?;
    let days = PlayDays::new(configuration.day_start, &configuration.timezone)?;
    let names = store.player_names()?;
    let plays = store.plays_starting_in(window_start, window_end)?;
    let mut by_player: HashMap<&PlayerId, Vec<&Play>> = HashMap::new();
    for stored in &plays {
        by_player.entry(&stored.play.player_id).or_default().push(&stored.play);
    }
    // Current players in their order, then removed ones who played.
    let mut order: Vec<&PlayerId> = configuration.players.iter().map(|player| &player.id).collect();
    let mut removed: Vec<&PlayerId> =
        by_player.keys().copied().filter(|id| names.contains_key(*id) && !order.contains(id)).collect();
    removed.sort_by_key(|id| &names[*id]);
    order.extend(removed);
    let players = order
        .into_iter()
        .map(|id| {
            let break_s = configuration
                .player(id)
                .and_then(|player| player.caps)
                .map_or(UNLIMITED_SESSION_BREAK_S, |caps| f64::from(caps.wait_min) * 60.0);
            player_report(id, &names[id], by_player.get(id).map_or(&[][..], Vec::as_slice), break_s, &days)
        })
        .collect();
    let consoles = store
        .devices()?
        .into_iter()
        .filter(|device| device.has_token && device.created_at < window_end)
        .map(|device| ConsoleNote {
            coverage: match device.last_seen {
                Some(last_seen) if last_seen >= window_end => Coverage::Complete,
                Some(last_seen) => Coverage::MissingSince { last_seen },
                None => Coverage::NeverSeen,
            },
            device_id: device.id,
            name: device.name,
        })
        .collect();
    Ok(Body { players, consoles })
}

fn player_report(id: &PlayerId, name: &str, plays: &[&Play], break_s: f64, days: &PlayDays) -> PlayerReport {
    let mut games: BTreeMap<(GameKind, &str), GameTotal> = BTreeMap::new();
    for play in plays {
        games
            .entry((play.game.kind, play.game.id.as_str()))
            .or_insert_with(|| GameTotal { kind: play.game.kind, name: play.game.name.clone(), played_s: 0.0 })
            .played_s += play.played_s;
    }
    let mut games: Vec<GameTotal> = games.into_values().collect();
    games.sort_by(|a, b| b.played_s.total_cmp(&a.played_s).then_with(|| a.name.cmp(&b.name)));
    let mut by_day: BTreeMap<Date, DayReport> = BTreeMap::new();
    for session in sessions(plays, break_s) {
        let day = days.day_of(session.start);
        let report = by_day.entry(day).or_insert_with(|| DayReport { day, played_s: 0.0, sessions: Vec::new() });
        let mut session_games: Vec<String> = Vec::new();
        for play in &session.plays {
            if !session_games.contains(&play.game.name) {
                session_games.push(play.game.name.clone());
            }
        }
        report.played_s += session.played_s;
        report.sessions.push(SessionReport {
            start: session.start,
            end: session.end,
            played_s: session.played_s,
            games: session_games,
        });
    }
    PlayerReport {
        player_id: id.clone(),
        name: name.to_owned(),
        total_s: plays.iter().map(|play| play.played_s).sum(),
        games,
        days: by_day.into_values().collect(),
    }
}

/// The phone notification of a report.
pub fn notification(report: &StoredReport, body: &Body, timezone: &TimeZone, public_url: &str) -> Notification {
    let local_day = |at: f64| timestamp(at).to_zoned_datetime(timezone.clone()).strftime("%b %-d").to_string();
    let mut lines: Vec<String> = body
        .players
        .iter()
        .map(|player| {
            let games: Vec<String> = player
                .games
                .iter()
                .take(NOTIFICATION_GAMES)
                .map(|game| format!("{} {}", game.name, format::duration(game.played_s)))
                .collect();
            if games.is_empty() {
                format!("{}: {}", player.name, format::duration(player.total_s))
            } else {
                format!("{}: {} ({})", player.name, format::duration(player.total_s), games.join(", "))
            }
        })
        .collect();
    for console in &body.consoles {
        match console.coverage {
            Coverage::Complete => {}
            Coverage::MissingSince { last_seen } => lines.push(format!(
                "{}: last heard {}, play since then missing",
                console.name,
                format::moment(last_seen, report.window_end, timezone),
            )),
            Coverage::NeverSeen => lines.push(format!("{}: never heard from", console.name)),
        }
    }
    Notification {
        title: format!("GameKid week {} to {}", local_day(report.window_start), local_day(report.window_end)),
        message: lines.join("\n"),
        url: format!("{public_url}/reports/{}", report.id),
    }
}

fn timezone_of(store: &Store) -> Result<TimeZone, AppError> {
    let settings = store.settings()?;
    Ok(PlayDays::new(settings.day_start, &settings.timezone)?.timezone().clone())
}

/// Makes the report of the latest scheduled moment if it is missing (and the database existed
/// then); returns its id.
pub fn generate_due(app: &App) -> Result<Option<i64>, AppError> {
    let now = app.now();
    let store = app.store();
    let timezone = timezone_of(&store)?;
    let schedule = app.options.report_schedule;
    let window_end = schedule.latest(&timezone, now);
    if window_end < store.created_at()? || now - window_end > CATCH_UP_S || store.report_ending_at(window_end)?.is_some() {
        return Ok(None);
    }
    let window_start = schedule.previous(&timezone, window_end);
    let body = build(&store, window_start, window_end)?;
    let id = store.insert_report(window_start, window_end, &serde_json::to_string(&body).expect("a report serializes"), now)?;
    tracing::info!("weekly report {id} made");
    Ok(Some(id))
}

/// Sends the notification of every recent report not delivered yet.
pub fn deliver_pending(app: &App) -> Result<(), AppError> {
    let Some(delivery) = &app.delivery else { return Ok(()) };
    let now = app.now();
    let store = app.store();
    let timezone = timezone_of(&store)?;
    for report in store.undelivered_reports()? {
        if now - report.window_end > CATCH_UP_S {
            continue;
        }
        let body: Body = serde_json::from_str(&report.body).expect("stored reports parse");
        match delivery.deliver(&notification(&report, &body, &timezone, &app.options.public_url)) {
            Ok(()) => store.mark_delivered(report.id, now)?,
            Err(error) => tracing::warn!("report {} not delivered yet: {error}", report.id),
        }
    }
    Ok(())
}

/// Rebuilds the reports that new play of `device` can change (its play started in their week, or
/// they say that its play is missing) and amends those whose content changed.
pub fn amend_after_play(app: &App, device: &DeviceId, changed_starts: &[f64]) -> Result<(), AppError> {
    let now = app.now();
    let store = app.store();
    for report in store.reports_ending_after(now - CONSOLE_RETENTION_S)? {
        let old: Body = serde_json::from_str(&report.body).expect("stored reports parse");
        let has_new_play = changed_starts.iter().any(|start| (report.window_start..report.window_end).contains(start));
        let was_missing = old
            .consoles
            .iter()
            .any(|console| &console.device_id == device && console.coverage != Coverage::Complete);
        if !has_new_play && !was_missing {
            continue;
        }
        let new = build(&store, report.window_start, report.window_end)?;
        if new != old {
            store.amend_report(report.id, &serde_json::to_string(&new).expect("a report serializes"), now)?;
            tracing::info!("weekly report {} amended", report.id);
        }
    }
    Ok(())
}
