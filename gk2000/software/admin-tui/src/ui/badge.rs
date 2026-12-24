//! Small styled pieces of text: swatches, meters, glyphs with a status, padded columns.
//!
//! Glyphs: `●` free or online, `◐` waiting, `■` done for the day, `▶` playing, `∞` unlimited,
//! `▲` something for a parent to act on, `○` offline. Every glyph is one cell wide.

use cursive::style::{Color, ColorStyle, Effect};
use cursive::utils::markup::StyledString;
use gamekid_admin_api::format::{self, ConsoleState};
use gamekid_admin_api::{Console, Dashboard, PlayerState};
use gamekid_core::{Availability, PlayerId};
use jiff::tz::TimeZone;

use super::theme::{ALERT, LIVE, MUTED, OK, TRACK, UNLIMITED, WARN};

/// The partial cells of a meter, by eighths (index 1 is one eighth).
const EIGHTHS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];

/// A colour swatch, two cells wide.
pub fn swatch(colour: [u8; 3]) -> StyledString {
    StyledString::styled("██", rgb(colour))
}

/// The swatch of a player of `dashboard`; a muted one for a removed player.
pub fn player_swatch(dashboard: &Dashboard, id: &PlayerId) -> StyledString {
    dashboard
        .player(id)
        .map_or_else(|| muted("██"), |state| swatch(state.player.colour))
}

pub fn rgb(colour: [u8; 3]) -> Color {
    Color::Rgb(colour[0], colour[1], colour[2])
}

/// `text` in `colour`.
pub fn coloured(text: impl Into<String>, colour: Color) -> StyledString {
    StyledString::styled(text.into(), colour)
}

pub fn muted(text: impl Into<String>) -> StyledString {
    coloured(text, MUTED)
}

pub fn bold(text: impl Into<String>) -> StyledString {
    StyledString::styled(text.into(), Effect::Bold)
}

/// `text` with every span in bold.
pub fn strong(mut text: StyledString) -> StyledString {
    for span in text.spans_attr_mut() {
        span.attr.effects.insert(Effect::Bold);
    }
    text
}

/// A bar of `cells` cells, filled to `fraction` (0 to 1) in `fill`, with an eighth-cell tip, on
/// the dim track colour.
pub fn meter(fraction: f64, cells: usize, fill: Color) -> StyledString {
    let eighths = (fraction.clamp(0.0, 1.0) * (cells * 8) as f64).round() as usize;
    let (whole_cells, tip_eighths) = (eighths / 8, eighths % 8);
    let mut bar = StyledString::styled("█".repeat(whole_cells), ColorStyle::new(fill, TRACK));
    let mut used = whole_cells;
    if tip_eighths > 0 {
        bar.append_styled(EIGHTHS[tip_eighths], ColorStyle::new(fill, TRACK));
        used += 1;
    }
    bar.append_styled(
        " ".repeat(cells.saturating_sub(used)),
        ColorStyle::back(TRACK),
    );
    bar
}

/// `text` cut to `width` characters (with "…") or padded with spaces to it.
pub fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return format!("{text:<width$}");
    }
    let mut cut: String = text.chars().take(width.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// "37m", "1h05", "45s": a duration in at most 5 characters, for chips.
pub fn short_duration(seconds: f64) -> String {
    let minutes = (seconds.max(0.0) / 60.0).floor() as u64;
    match minutes {
        0 => format!("{}s", seconds.max(0.0).floor() as u64),
        1..60 => format!("{minutes}m"),
        _ => format!("{}h{:02}", minutes / 60, minutes % 60),
    }
}

/// The colour of a player's availability: the traffic light.
pub fn availability_colour(availability: Availability) -> Color {
    match availability {
        Availability::Free => OK,
        Availability::Waiting => WARN,
        Availability::DayOver => ALERT,
    }
}

/// The player's state now, with its glyph: playing, no cartridge, unlimited, then the
/// availability ("● 12 min left", "◐ waiting until 14:41", "■ done · back tomorrow 04:00").
pub fn standing(state: &PlayerState, now: f64, tz: &TimeZone) -> StyledString {
    let standing = &state.standing;
    let colour = availability_colour(standing.availability);
    if let Some(console) = &state.playing_on {
        let mut text = coloured(format!("▶ on {console}"), LIVE);
        match standing.left_s {
            Some(left_s) => {
                text.append_styled(format!(" · {} left", format::duration(left_s)), colour);
            }
            None => text.append_styled(" · ∞", UNLIMITED),
        }
        return text;
    }
    if state.player.cartridges.is_empty() {
        return coloured("▲ no cartridge", ALERT);
    }
    if state.player.caps.is_none() {
        return coloured("∞ unlimited", UNLIMITED);
    }
    let glyph = match standing.availability {
        Availability::Free => "●",
        Availability::Waiting => "◐",
        Availability::DayOver => "■",
    };
    coloured(
        format!("{glyph} {}", format::standing_short(standing, now, tz)),
        colour,
    )
}

/// Today's play against the daily cap, as a meter in the availability's colour; blank cells for
/// an unlimited player.
pub fn day_meter(state: &PlayerState, cells: usize) -> StyledString {
    let Some(caps) = state.player.caps else {
        return StyledString::plain(" ".repeat(cells));
    };
    let fraction = state.standing.today_s / (f64::from(caps.daily_min) * 60.0);
    meter(
        fraction,
        cells,
        availability_colour(state.standing.availability),
    )
}

/// "37/60 min" (today against the daily cap), or today's play of an unlimited player ("" if
/// none).
pub fn day_use(state: &PlayerState) -> String {
    let today_min = (state.standing.today_s / 60.0).floor() as u64;
    match state.player.caps {
        Some(caps) => format!("{today_min}/{} min", caps.daily_min),
        None if state.standing.today_s >= 60.0 => format::duration(state.standing.today_s),
        None => String::new(),
    }
}

/// The glyph of a console's state: a green `●` online, a muted `○` otherwise.
pub fn console_glyph(state: ConsoleState) -> StyledString {
    match state {
        ConsoleState::Online => coloured("●", OK),
        ConsoleState::Offline { .. } | ConsoleState::NeverConnected => muted("○"),
    }
}

/// "online", "offline since 13:45" or "never connected".
pub fn console_words(state: ConsoleState, now: f64, tz: &TimeZone) -> String {
    match state {
        ConsoleState::Online => "online".to_owned(),
        ConsoleState::Offline { since } => {
            format!("offline since {}", format::moment(since, now, tz))
        }
        ConsoleState::NeverConnected => "never connected".to_owned(),
    }
}

/// What is wrong with a console, each with its glyph: "▲ token revoked", "▲ clock 3 min ahead".
pub fn console_problems(console: &Console) -> Vec<StyledString> {
    let mut problems = Vec::new();
    if !console.has_token {
        problems.push(coloured("▲ token revoked", ALERT));
    }
    problems.extend(
        format::console_warnings(console)
            .into_iter()
            .map(|warning| coloured(format!("▲ {warning}"), WARN)),
    );
    problems
}

/// A footer: each key in the accent colour, then its label.
pub fn keys(hints: &[(&str, &str)]) -> StyledString {
    let mut text = StyledString::new();
    for (key, label) in hints {
        text.append_plain(" ");
        text.append(strong(StyledString::styled(*key, super::theme::ACCENT)));
        if label.is_empty() {
            text.append_plain(" ");
        } else {
            text.append_styled(format!(" {label} "), MUTED);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(text: &StyledString) -> String {
        text.source().to_owned()
    }

    #[test]
    fn meters() {
        assert_eq!(source(&meter(0.0, 4, OK)), "    ");
        assert_eq!(source(&meter(1.0, 4, OK)), "████");
        assert_eq!(source(&meter(2.0, 4, OK)), "████");
        // 0.5 of 3 cells: 12 eighths, one full cell and a half.
        assert_eq!(source(&meter(0.5, 3, OK)), "█▌ ");
        assert_eq!(source(&meter(1.0 / 32.0, 4, OK)), "▏   ");
    }

    #[test]
    fn fitting() {
        assert_eq!(fit("Robin", 7), "Robin  ");
        assert_eq!(fit("Grown-ups", 6), "Grown…");
    }

    #[test]
    fn short_durations() {
        assert_eq!(short_duration(44.0), "44s");
        assert_eq!(short_duration(37.0 * 60.0), "37m");
        assert_eq!(short_duration(90.0 * 60.0), "1h30");
    }
}
