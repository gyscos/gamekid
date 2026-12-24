//! Weekly reports: the list, a preview of the selected one, and one report.

use cursive::Cursive;
use cursive::View;
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::views::{LinearLayout, SelectView, TextView};
use gamekid_admin_api::report::PlayerReport;
use gamekid_admin_api::{Dashboard, FullReport, ReportList, ReportSummary, format};
use gamekid_admin_client::Client;
use gamekid_core::days::timestamp;
use jiff::tz::TimeZone;

use super::badge::{self, coloured, fit, muted};
use super::dashboard::replace_items;
use super::theme::{ACCENT, ALERT, OK, WARN};
use super::{Layout, add_dialog, dialog, panel, request};

const LIST: &str = "reports-list";
const HEADER: &str = "reports-header";
const EMPTY: &str = "reports-empty";
const PREVIEW: &str = "reports-preview";
const PREVIEW_PANEL: &str = "reports-preview-panel";
/// Width of the list in the wide layout.
const LIST_COLS: usize = 54;
const WEEK_COLS: usize = 18;
const NAME_COLS: usize = 12;
/// Width of a player's bar.
const PLAYER_METER_CELLS: usize = 20;
/// Width of a game's bar.
const GAME_METER_CELLS: usize = 10;

pub fn view(layout: Layout) -> impl View + use<> {
    let list = SelectView::<i64>::new()
        .on_submit(|siv, id: &i64| open(siv, *id))
        .on_select(|siv, id: &i64| preview(siv, *id))
        .with_name(LIST);
    let content = LinearLayout::vertical()
        .child(TextView::new("").no_wrap().with_name(HEADER))
        .child(TextView::new("").with_name(EMPTY))
        .child(list.scrollable().full_height())
        .child(TextView::new(muted("Enter: open the full report")));
    let list_panel = panel("Weekly reports", content);
    match layout {
        Layout::Wide => {
            let preview = panel("", TextView::new("").with_name(PREVIEW).scrollable())
                .with_name(PREVIEW_PANEL)
                .full_width();
            LinearLayout::horizontal()
                .child(list_panel.fixed_width(LIST_COLS))
                .child(preview)
                .full_height()
        }
        Layout::Narrow => LinearLayout::horizontal()
            .child(list_panel.full_width())
            .full_height(),
    }
}

pub fn reload(siv: &mut Cursive) {
    request(siv, Client::reports, |siv, list| draw(siv, &list));
}

fn draw(siv: &mut Cursive, list: &ReportList) {
    let now = super::service_now(siv);
    let tz = super::timezone(siv);
    let items = list
        .reports
        .iter()
        .map(|report| (row_label(report, now, &tz), report.id))
        .collect();
    let mut selected = None;
    siv.call_on_name(LIST, |select: &mut SelectView<i64>| {
        replace_items(select, items, PartialEq::eq);
        selected = select.selection();
    });
    let (header, empty) = if list.reports.is_empty() {
        (
            StyledString::new(),
            muted("No report yet: the first one comes at the end of the week."),
        )
    } else {
        (
            muted(format!("  {} Status", fit("Week", WEEK_COLS))),
            StyledString::new(),
        )
    };
    siv.call_on_name(HEADER, |view: &mut TextView| view.set_content(header));
    siv.call_on_name(EMPTY, |view: &mut TextView| view.set_content(empty));
    if let Some(id) = selected {
        preview(siv, *id);
    }
    super::refocus(siv);
}

/// "Dec 14 to Dec 21   ◐ amended 13:54 · ● notified".
fn row_label(report: &ReportSummary, now: f64, tz: &TimeZone) -> StyledString {
    let mut label = StyledString::plain(fit(
        &short_week(report.window_start, report.window_end, tz),
        WEEK_COLS,
    ));
    label.append_plain(" ");
    if let Some(at) = report.amended_at {
        label.append(coloured(
            format!("◐ amended {} ", format::moment(at, now, tz)),
            WARN,
        ));
    }
    if report.delivered_at.is_some() {
        label.append(coloured("● notified", OK));
    }
    label
}

/// "Dec 14 to Dec 21": the dates of a week, for the list.
fn short_week(start: f64, end: f64, tz: &TimeZone) -> String {
    let date = |at: f64| {
        timestamp(at)
            .to_zoned_datetime(tz.clone())
            .strftime("%b %-d")
            .to_string()
    };
    format!("{} to {}", date(start), date(end))
}

/// Fetches the report and shows it in the preview (wide layout only).
fn preview(siv: &mut Cursive, id: i64) {
    if super::layout(siv) != Layout::Wide {
        return;
    }
    request(
        siv,
        move |client| client.report(id),
        move |siv, report| {
            let is_selected = siv
                .call_on_name(LIST, |select: &mut SelectView<i64>| {
                    select.selection().is_some_and(|selected| *selected == id)
                })
                .unwrap_or(false);
            if !is_selected {
                return;
            }
            let tz = super::timezone(siv);
            let Some(dashboard) = super::dashboard(siv) else {
                return;
            };
            let title = StyledString::plain(format::week(
                report.summary.window_start,
                report.summary.window_end,
                &tz,
            ));
            let mut text = coverage_text(&report, &tz);
            text.append(totals_text(&report, &dashboard));
            siv.call_on_name(PREVIEW, |view: &mut TextView| view.set_content(text));
            super::set_panel_title(siv, PREVIEW_PANEL, title);
        },
    );
}

fn open(siv: &mut Cursive, id: i64) {
    request(
        siv,
        move |client| client.report(id),
        |siv, report| {
            let tz = super::timezone(siv);
            let now = super::service_now(siv);
            let Some(dashboard) = super::dashboard(siv) else {
                return;
            };
            let title = format::week(report.summary.window_start, report.summary.window_end, &tz);
            let text = report_text(&report, &dashboard, now, &tz);
            add_dialog(
                siv,
                dialog(TextView::new(text).scrollable().min_width(70))
                    .title(title)
                    .dismiss_button("Close"),
            );
        },
    );
}

/// The consoles whose play the report misses, one line each.
fn coverage_text(report: &FullReport, tz: &TimeZone) -> StyledString {
    let mut text = StyledString::new();
    for note in report
        .body
        .consoles
        .iter()
        .filter_map(|console| format::coverage(console, report.summary.window_end, tz))
    {
        text.append(coloured(format!("▲ {note}\n"), ALERT));
    }
    if !text.is_empty() {
        text.append_plain("\n");
    }
    text
}

/// A line per player: swatch, name, a bar against the largest total, the total.
fn totals_text(report: &FullReport, dashboard: &Dashboard) -> StyledString {
    let largest_s = largest_total_s(report);
    let mut text = StyledString::new();
    for (index, player) in report.body.players.iter().enumerate() {
        if index > 0 {
            text.append_plain("\n");
        }
        text.append(player_line(player, dashboard, largest_s));
    }
    if report.body.players.is_empty() {
        text.append(muted("No play this week."));
    }
    text
}

fn largest_total_s(report: &FullReport) -> f64 {
    report
        .body
        .players
        .iter()
        .map(|player| player.total_s)
        .fold(0.0, f64::max)
}

fn player_line(player: &PlayerReport, dashboard: &Dashboard, largest_s: f64) -> StyledString {
    let mut line = badge::player_swatch(dashboard, &player.player_id);
    line.append(badge::bold(format!(" {} ", fit(&player.name, NAME_COLS))));
    let fraction = if largest_s > 0.0 {
        player.total_s / largest_s
    } else {
        0.0
    };
    line.append(badge::meter(fraction, PLAYER_METER_CELLS, ACCENT));
    line.append_plain(format!("  {}", format::duration(player.total_s)));
    line
}

fn report_text(
    report: &FullReport,
    dashboard: &Dashboard,
    now: f64,
    tz: &TimeZone,
) -> StyledString {
    let summary = &report.summary;
    let mut text = muted(format!(
        "Made {}",
        format::moment(summary.generated_at, now, tz)
    ));
    if let Some(at) = summary.amended_at {
        text.append_styled(
            format!(
                ", amended {} (late play arrived)",
                format::moment(at, now, tz)
            ),
            WARN,
        );
    }
    text.append(muted(".\n\n"));
    text.append(coverage_text(report, tz));
    let largest_s = largest_total_s(report);
    for player in &report.body.players {
        text.append(player_line(player, dashboard, largest_s));
        text.append_plain("\n");
        let top_game_s = player
            .games
            .iter()
            .map(|game| game.played_s)
            .fold(0.0, f64::max);
        for game in &player.games {
            let fraction = if top_game_s > 0.0 {
                game.played_s / top_game_s
            } else {
                0.0
            };
            text.append_plain(format!("   {:>7}  ", format::duration(game.played_s)));
            text.append(badge::meter(fraction, GAME_METER_CELLS, ACCENT));
            text.append_plain(format!("  {}\n", game.name));
        }
        for day in player.days.iter().rev() {
            let sessions = match day.sessions.len() {
                1 => "1 session".to_owned(),
                count => format!("{count} sessions"),
            };
            text.append(badge::bold(format!(
                "   {} · {} · ",
                format::day(day.day),
                format::duration(day.played_s)
            )));
            text.append(muted(format!("{sessions}\n")));
            for session in &day.sessions {
                text.append(muted(format!(
                    "     {}–{}  ",
                    format::clock(session.start, tz),
                    format::clock(session.end, tz)
                )));
                text.append_plain(format!(
                    "{:>7}  {}\n",
                    format::duration(session.played_s),
                    session.games.join(", ")
                ));
            }
        }
        text.append_plain("\n");
    }
    text
}
