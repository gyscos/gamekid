//! Play history: everyone's or one player's, over the last days.

use std::collections::HashMap;

use cursive::Cursive;
use cursive::View;
use cursive::traits::{Nameable, Resizable};
use cursive::utils::markup::StyledString;
use cursive::views::{DummyView, EditView, LinearLayout, SelectView, TextView};
use gamekid_admin_api::{Dashboard, HISTORY_DAYS, HistoryDay, MAX_HISTORY_DAYS, format};
use gamekid_admin_client::HistoryQuery;
use gamekid_core::PlayerId;
use jiff::tz::TimeZone;

use super::badge::{self, fit, muted};
use super::theme::LIVE;
use super::{field, form_error, panel, popup, request, scrolled_text, set_form_error};

const PLAYER: &str = "history-player";
const DAYS: &str = "history-days";
const TEXT: &str = "history-text";
const TOTAL: &str = "history-total";
/// Columns that the scroll bar and its padding take.
const SCROLLBAR_COLS: usize = 3;
/// The game column is at most this wide, and at least [`MIN_GAME_COLS`].
const GAME_COLS: usize = 30;
const MIN_GAME_COLS: usize = 8;
/// Width of a play's line without the player, the game and the console: the times, the
/// duration, the gaps and "  ▶ playing".
const PLAY_COLS: usize = 2 + 11 + 2 + 7 + 2 + 1 + 11;
const NAME_COLS: usize = 10;
/// The shortest rule on a day's line.
const MIN_RULE_COLS: usize = 3;

pub fn view(siv: &mut Cursive) -> impl View + use<> {
    let mut players = popup::<Option<PlayerId>>();
    players.add_item("Everyone", None);
    if let Some(dashboard) = super::dashboard(siv) {
        // A popup's menu shows its labels without their colours: no swatch.
        for state in &dashboard.players {
            players.add_item(state.player.name.clone(), Some(state.player.id.clone()));
        }
    }
    let players = players.on_submit(|siv, _: &Option<PlayerId>| reload(siv));
    let days = field()
        .content(HISTORY_DAYS.to_string())
        .on_submit(|siv, _| reload(siv))
        .with_name(DAYS)
        .fixed_width(4);
    let filters = LinearLayout::horizontal()
        .child(TextView::new(muted("Player ")))
        .child(players.with_name(PLAYER))
        .child(TextView::new(muted("     Days ")))
        .child(days)
        .child(TextView::new(muted(format!("  1 to {MAX_HISTORY_DAYS}"))))
        .child(DummyView.full_width())
        .child(TextView::new("").no_wrap().with_name(TOTAL));
    LinearLayout::vertical()
        .child(panel(
            "Filter",
            LinearLayout::vertical().child(filters).child(form_error()),
        ))
        .child(panel("Play, latest first", scrolled_text(TEXT)).full_height())
}

pub fn reload(siv: &mut Cursive) {
    let player = siv
        .call_on_name(PLAYER, |select: &mut SelectView<Option<PlayerId>>| {
            select.selection().and_then(|player| (*player).clone())
        })
        .flatten();
    let days_text = siv
        .call_on_name(DAYS, |view: &mut EditView| {
            view.get_content().trim().to_owned()
        })
        .unwrap_or_default();
    let Some(days) = days_text
        .parse::<u32>()
        .ok()
        .filter(|days| (1..=MAX_HISTORY_DAYS).contains(days))
    else {
        set_form_error(
            siv,
            &format!("The days must be a whole number from 1 to {MAX_HISTORY_DAYS}."),
        );
        return;
    };
    super::clear_form_error(siv);
    let columns = Columns {
        has_players: player.is_none(),
        cols: super::content_cols(siv).saturating_sub(super::PANEL_COLS + SCROLLBAR_COLS),
    };
    let query = HistoryQuery { days, player };
    request(
        siv,
        move |client| client.history(&query),
        move |siv, history| {
            let tz = super::timezone(siv);
            let Some(dashboard) = super::dashboard(siv) else {
                return;
            };
            let text = history_text(&history.days, &dashboard, &tz, &columns);
            let total_s: f64 = history.days.iter().map(|day| day.played_s).sum();
            let total = badge::bold(format!(
                "{} in {days} {}",
                format::duration(total_s),
                if days == 1 { "day" } else { "days" }
            ));
            siv.call_on_name(TEXT, |view: &mut TextView| view.set_content(text));
            siv.call_on_name(TOTAL, |view: &mut TextView| view.set_content(total));
        },
    );
}

/// The columns of the history.
struct Columns {
    /// Each play names its player (the history of everyone).
    has_players: bool,
    /// Width of the text.
    cols: usize,
}

/// Play by day: a rule with the day's total and a chip per player, then the plays.
fn history_text(
    days: &[HistoryDay],
    dashboard: &Dashboard,
    tz: &TimeZone,
    columns: &Columns,
) -> StyledString {
    if days.is_empty() {
        return muted("No play.");
    }
    let console_cols = days
        .iter()
        .flat_map(|day| &day.plays)
        .map(|play| play.console.chars().count())
        .max()
        .unwrap_or(0);
    let player_cols = if columns.has_players {
        NAME_COLS + 4
    } else {
        0
    };
    let game_cols = columns
        .cols
        .saturating_sub(PLAY_COLS + player_cols + console_cols)
        .clamp(MIN_GAME_COLS, GAME_COLS);
    let mut text = StyledString::new();
    for (index, day) in days.iter().enumerate() {
        if index > 0 {
            text.append_plain("\n");
        }
        text.append(day_rule(day, dashboard, columns));
        for play in &day.plays {
            text.append(muted(format!(
                "\n  {}–{}  ",
                format::clock(play.play.start, tz),
                format::clock(play.play.end, tz)
            )));
            if columns.has_players {
                text.append(badge::player_swatch(dashboard, &play.play.player_id));
                text.append_plain(format!(" {} ", fit(&play.player, NAME_COLS)));
            }
            text.append(badge::bold(format!(
                "{:>7}",
                format::duration(play.play.played_s)
            )));
            text.append_plain(format!("  {} ", fit(&play.play.game.name, game_cols)));
            text.append(muted(play.console.clone()));
            if play.play.is_open {
                text.append_styled("  ▶ playing", LIVE);
            }
        }
        text.append_plain("\n");
    }
    text
}

/// "Mon Dec 21 · 2 h 25 ──────── ██ 37m  ██ 20m": the chips are the players' totals.
fn day_rule(day: &HistoryDay, dashboard: &Dashboard, columns: &Columns) -> StyledString {
    let mut totals: Vec<(&PlayerId, f64)> = Vec::new();
    let mut index: HashMap<&PlayerId, usize> = HashMap::new();
    for play in &day.plays {
        let id = &play.play.player_id;
        let position = *index.entry(id).or_insert_with(|| {
            totals.push((id, 0.0));
            totals.len() - 1
        });
        totals[position].1 += play.play.played_s;
    }
    // Chips in the dashboard's order of players; removed players last.
    totals.sort_by_key(|(id, _)| {
        dashboard
            .players
            .iter()
            .position(|state| &state.player.id == *id)
            .unwrap_or(usize::MAX)
    });
    let head = format!(
        "{} · {} ",
        format::day(day.day),
        format::duration(day.played_s)
    );
    let mut chips = StyledString::new();
    if columns.has_players {
        for (index, (id, played_s)) in totals.iter().enumerate() {
            chips.append_plain(if index == 0 { " " } else { "  " });
            chips.append(badge::player_swatch(dashboard, id));
            chips.append_plain(format!(" {}", badge::short_duration(*played_s)));
        }
    }
    let used = head.chars().count() + chips.width();
    let rule = "─".repeat(columns.cols.saturating_sub(used).max(MIN_RULE_COLS));
    let mut text = badge::bold(head);
    text.append(muted(rule));
    text.append(chips);
    text
}
