//! Durations, times, standings and warnings as the parents' front ends (the web page, the
//! terminal UI) and the notifications show them.

use gamekid_core::days::timestamp;
use gamekid_core::{Availability, Caps, Standing};
use jiff::tz::TimeZone;

use crate::report::{ConsoleNote, Coverage};
use crate::{Console, SKEW_WARNING_S};

/// "45 s", "25 min", "1 h 05".
pub fn duration(seconds: f64) -> String {
    let seconds = seconds.max(0.0);
    let minutes = (seconds / 60.0).floor() as u64;
    if minutes < 1 {
        return format!("{} s", seconds.floor() as u64);
    }
    if minutes < 60 {
        return format!("{minutes} min");
    }
    format!("{} h {:02}", minutes / 60, minutes % 60)
}

/// "15:05".
pub fn clock(at: f64, timezone: &TimeZone) -> String {
    timestamp(at)
        .to_zoned_datetime(timezone.clone())
        .strftime("%H:%M")
        .to_string()
}

/// "15:05" when on the same local date as `now`, else "Mon Jan 11 15:05".
pub fn moment(at: f64, now: f64, timezone: &TimeZone) -> String {
    let zoned = timestamp(at).to_zoned_datetime(timezone.clone());
    if zoned.date() == timestamp(now).to_zoned_datetime(timezone.clone()).date() {
        return zoned.strftime("%H:%M").to_string();
    }
    zoned.strftime("%a %b %-d %H:%M").to_string()
}

/// "Mon Jan 11".
pub fn day(date: jiff::civil::Date) -> String {
    date.strftime("%a %b %-d").to_string()
}

/// "just now", "42 s ago", "5 min ago", "3 h ago", "2 days ago".
pub fn ago(seconds: f64) -> String {
    let seconds = seconds.max(0.0).floor() as u64;
    match seconds {
        0..5 => "just now".to_owned(),
        5..120 => format!("{seconds} s ago"),
        120..7200 => format!("{} min ago", seconds / 60),
        7200..172_800 => format!("{} h ago", seconds / 3600),
        _ => format!("{} days ago", seconds / 86400),
    }
}

/// RFC 3339 in UTC, to the second ("2027-01-11T20:50:00Z").
pub fn rfc3339(at: f64) -> String {
    timestamp(at.round()).to_string()
}

/// "#9a5cc8".
pub fn colour_hex(colour: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2])
}

/// `[r, g, b]` from "#9a5cc8".
pub fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// "Mon Jan 11 20:00 to Sun Jan 17 20:00": a report's week.
pub fn week(window_start: f64, window_end: f64, timezone: &TimeZone) -> String {
    let local = |at: f64| {
        timestamp(at)
            .to_zoned_datetime(timezone.clone())
            .strftime("%a %b %-d %H:%M")
            .to_string()
    };
    format!("{} to {}", local(window_start), local(window_end))
}

/// "unlimited", "free, 25 min left", "waiting until 15:05", "done for the day, back at 04:00".
pub fn standing(standing: &Standing, now: f64, timezone: &TimeZone) -> String {
    let back = || {
        standing
            .back_at
            .map_or_else(String::new, |at| moment(at, now, timezone))
    };
    match (standing.availability, standing.left_s) {
        (Availability::Free, None) => "unlimited".to_owned(),
        (Availability::Free, Some(left_s)) => format!("free, {} left", duration(left_s)),
        (Availability::Waiting, _) => format!("waiting until {}", back()),
        (Availability::DayOver, _) => format!("done for the day, back at {}", back()),
    }
}

/// The standing in a few words, for a column: "12 min left", "unlimited", "waiting until 15:05",
/// "done · back tomorrow 04:00".
pub fn standing_short(standing: &Standing, now: f64, timezone: &TimeZone) -> String {
    let back = || {
        standing
            .back_at
            .map_or_else(String::new, |at| day_and_clock(at, now, timezone))
    };
    match (standing.availability, standing.left_s) {
        (Availability::Free, None) => "unlimited".to_owned(),
        (Availability::Free, Some(left_s)) => format!("{} left", duration(left_s)),
        (Availability::Waiting, _) => format!("waiting until {}", back()),
        (Availability::DayOver, _) => format!("done · back {}", back()),
    }
}

/// "15:05" on the same local date as `now`, "tomorrow 15:05" on the next one, else
/// "Mon Jan 11 15:05".
pub fn day_and_clock(at: f64, now: f64, timezone: &TimeZone) -> String {
    let zoned = timestamp(at).to_zoned_datetime(timezone.clone());
    let today = timestamp(now).to_zoned_datetime(timezone.clone()).date();
    if today
        .tomorrow()
        .is_ok_and(|tomorrow| tomorrow == zoned.date())
    {
        return format!("tomorrow {}", zoned.strftime("%H:%M"));
    }
    moment(at, now, timezone)
}

/// A console that called within this time is online: it posts every 30 s and long-polls for up
/// to 60 s.
pub const ONLINE_WITHIN_S: f64 = 120.0;

/// Whether a console is in contact with the service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConsoleState {
    /// It called within [`ONLINE_WITHIN_S`].
    Online,
    /// Its last call was at `since` (service clock).
    Offline {
        since: f64,
    },
    NeverConnected,
}

pub fn console_state(console: &Console, now: f64) -> ConsoleState {
    match console.last_seen {
        None => ConsoleState::NeverConnected,
        Some(at) if now - at <= ONLINE_WITHIN_S => ConsoleState::Online,
        Some(since) => ConsoleState::Offline { since },
    }
}

/// "Sundays at 20:00" from the schedule of the weekly report (`sun 20:00`); any other text as
/// it is.
pub fn report_schedule(text: &str) -> String {
    const DAYS: [(&str, &str); 7] = [
        ("mon", "Mondays"),
        ("tue", "Tuesdays"),
        ("wed", "Wednesdays"),
        ("thu", "Thursdays"),
        ("fri", "Fridays"),
        ("sat", "Saturdays"),
        ("sun", "Sundays"),
    ];
    let Some((day, time)) = text.trim().split_once(' ') else {
        return text.to_owned();
    };
    DAYS.iter()
        .find(|(short, _)| short.eq_ignore_ascii_case(day))
        .map_or_else(
            || text.to_owned(),
            |(_, days)| format!("{days} at {}", time.trim()),
        )
}

/// "unlimited" or "30 min per session, 60 min per day, wait 20 min".
pub fn caps(caps: Option<Caps>) -> String {
    caps.map_or_else(
        || "unlimited".to_owned(),
        |caps| {
            format!(
                "{} min per session, {} min per day, wait {} min",
                caps.session_min, caps.daily_min, caps.wait_min
            )
        },
    )
}

/// What is wrong with a console: its clock is off, or it refused the configuration.
pub fn console_warnings(console: &Console) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Some(skew_s) = console.skew_s.filter(|skew| skew.abs() > SKEW_WARNING_S) {
        let direction = if skew_s > 0.0 { "ahead" } else { "behind" };
        warnings.push(format!("clock {} {direction}", duration(skew_s.abs())));
    }
    if let Some(error) = console
        .status
        .as_ref()
        .and_then(|status| status.config_error.as_ref())
    {
        warnings.push(format!("refused the configuration: {error}"));
    }
    warnings
}

/// Why a report misses some of a console's play, if it does.
pub fn coverage(note: &ConsoleNote, window_end: f64, timezone: &TimeZone) -> Option<String> {
    match note.coverage {
        Coverage::Complete => None,
        Coverage::MissingSince { last_seen } => Some(format!(
            "{} was last heard from {}: its play since then is missing.",
            note.name,
            moment(last_seen, window_end, timezone),
        )),
        Coverage::NeverSeen => Some(format!(
            "{} has never connected: its play is missing.",
            note.name
        )),
    }
}

/// The lines of a console's `/etc/gamekid/admin.toml`.
pub fn admin_toml(service_url: &str, token: &str) -> String {
    format!("url = \"{service_url}\"\ntoken = \"{token}\"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration(44.9), "44 s");
        assert_eq!(duration(25.0 * 60.0), "25 min");
        assert_eq!(duration(65.0 * 60.0), "1 h 05");
    }

    #[test]
    fn colours() {
        assert_eq!(parse_colour("#9a5cc8"), Some([0x9a, 0x5c, 0xc8]));
        assert_eq!(colour_hex([0x9a, 0x5c, 0xc8]), "#9a5cc8");
        assert_eq!(parse_colour("9a5cc8"), None);
        assert_eq!(parse_colour("#9a5cc"), None);
    }

    #[test]
    fn times() {
        let new_york = TimeZone::get("America/New_York").unwrap();
        // 2027-01-11 20:50 UTC = 15:50 EST, a Monday.
        assert_eq!(clock(1_799_700_600.0, &new_york), "15:50");
        assert_eq!(
            moment(1_799_700_600.0, 1_799_700_600.0 + 86400.0, &new_york),
            "Mon Jan 11 15:50"
        );
        assert_eq!(rfc3339(1_799_700_600.2), "2027-01-11T20:50:00Z");
    }

    #[test]
    fn standings() {
        let new_york = TimeZone::get("America/New_York").unwrap();
        let now = 1_799_700_600.0;
        let waiting = Standing {
            today_s: 1800.0,
            session_s: 1800.0,
            availability: Availability::Waiting,
            left_s: Some(0.0),
            session_left_s: Some(0.0),
            day_left_s: Some(1800.0),
            back_at: Some(now + 600.0),
        };
        assert_eq!(standing(&waiting, now, &new_york), "waiting until 16:00");
        assert_eq!(caps(None), "unlimited");
        assert_eq!(
            standing_short(&waiting, now, &new_york),
            "waiting until 16:00"
        );
        // 15:50 now: back at 04:00 the next morning.
        let day_over = Standing {
            availability: Availability::DayOver,
            back_at: Some(now + 12.0 * 3600.0 + 10.0 * 60.0),
            ..waiting
        };
        assert_eq!(
            standing_short(&day_over, now, &new_york),
            "done · back tomorrow 04:00"
        );
        let free = Standing {
            availability: Availability::Free,
            left_s: Some(720.0),
            back_at: None,
            ..waiting
        };
        assert_eq!(standing_short(&free, now, &new_york), "12 min left");
    }

    #[test]
    fn console_states() {
        let now = 1_799_700_600.0;
        let mut console = Console {
            id: crate::DeviceId("d_1".to_owned()),
            name: "gk2000".to_owned(),
            created_at: now - 86400.0,
            last_seen: None,
            skew_s: None,
            status: None,
            status_at: None,
            has_token: true,
        };
        assert_eq!(console_state(&console, now), ConsoleState::NeverConnected);
        console.last_seen = Some(now - ONLINE_WITHIN_S);
        assert_eq!(console_state(&console, now), ConsoleState::Online);
        console.last_seen = Some(now - ONLINE_WITHIN_S - 1.0);
        assert_eq!(
            console_state(&console, now),
            ConsoleState::Offline {
                since: now - ONLINE_WITHIN_S - 1.0
            }
        );
    }

    #[test]
    fn report_schedules() {
        assert_eq!(report_schedule("sun 20:00"), "Sundays at 20:00");
        assert_eq!(report_schedule("Mon 13:52"), "Mondays at 13:52");
        assert_eq!(report_schedule("someday"), "someday");
    }
}
